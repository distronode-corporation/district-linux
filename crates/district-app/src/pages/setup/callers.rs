// SPDX-FileCopyrightText: Distronode Corporation
//
// SPDX-License-Identifier: Apache-2.0

//! Step 4, what callers should know: the time zone, the address, the opening
//! hours (with a draft read from the website), the services and the
//! questions. A service or a question switched off is kept as a draft the
//! receptionist does not use.
//!
//! The lists' rows are drawn from a copy of the core's values, kept as the
//! step was last drawn, so a row's edit sends the whole row as the core takes
//! it.

use std::cell::RefCell;
use std::rc::Rc;

use district_core::setup::facts::{
    self, AddressDraft, DayDraft, DayState, FaqDraft, Interval, ServiceDraft, Weekday, limit,
};
use district_core::{CallersEvent, CallersStep, SetupEvent, SignedIn};

use crate::adw;
use crate::adw::prelude::*;
use crate::gtk;
use crate::l10n::{lang, setup_text};
use crate::pages::settings_kit::{Choices, Echoed};

use super::SetupPage;
use super::kit::{
    action, column, draw_error, entry, error_line, group, note, picker, primary, wizard,
};

fn event(event: CallersEvent) -> district_core::Event {
    wizard(SetupEvent::Callers(event))
}

/// A day's name.
fn day_name(day: Weekday) -> &'static str {
    let l = lang();
    match day {
        Weekday::Mon => setup_text::setup_callers_day_mon(l),
        Weekday::Tue => setup_text::setup_callers_day_tue(l),
        Weekday::Wed => setup_text::setup_callers_day_wed(l),
        Weekday::Thu => setup_text::setup_callers_day_thu(l),
        Weekday::Fri => setup_text::setup_callers_day_fri(l),
        Weekday::Sat => setup_text::setup_callers_day_sat(l),
        Weekday::Sun => setup_text::setup_callers_day_sun(l),
    }
}

/// The three states a day can be set to, named.
fn day_states() -> Vec<(DayState, String)> {
    let l = lang();
    vec![
        (
            DayState::NotSet,
            setup_text::setup_callers_day_not_set(l).to_owned(),
        ),
        (
            DayState::Closed,
            setup_text::setup_callers_day_closed(l).to_owned(),
        ),
        (
            DayState::Open,
            setup_text::setup_callers_day_open(l).to_owned(),
        ),
    ]
}

/// The times a period opens at (every half hour of the day) or closes at
/// (every half hour after midnight, to midnight at the end of the day).
fn times(closing: bool) -> Vec<(u16, String)> {
    let (first, last) = if closing {
        (30, 24 * 60)
    } else {
        (0, 24 * 60 - 30)
    };
    (first..=last)
        .step_by(30)
        .map(|minutes| (minutes, Interval::text(minutes)))
        .collect()
}

/// The parts the step shows: the website's hours waiting to be confirmed,
/// each day's state and periods, and how many services and questions.
pub(super) fn shape(step: &CallersStep) -> String {
    let days: Vec<String> = step
        .hours
        .iter()
        .map(|day| format!("{:?}{}", day.state, day.intervals.len()))
        .collect();
    format!(
        "{}:{}:{}:{}",
        step.hours_draft_pending,
        days.join(","),
        step.services.len(),
        step.faqs.len()
    )
}

/// The values the rows were last drawn with, which a row's edit starts from.
#[derive(Debug, Default)]
struct Drawn {
    address: AddressDraft,
    hours: Vec<DayDraft>,
    services: Vec<ServiceDraft>,
    faqs: Vec<FaqDraft>,
}

type Shared = Rc<RefCell<Drawn>>;

/// One part of the address: its row's title and name, and how it is read
/// from and written into the address.
type AddressPart = (
    &'static str,
    &'static str,
    fn(&AddressDraft) -> &str,
    fn(&mut AddressDraft, String),
);

/// A text row bound to one part of the address.
#[derive(Debug)]
struct AddressField {
    row: adw::EntryRow,
    echo: Rc<Echoed>,
    get: fn(&AddressDraft) -> &str,
}

/// One opening period's two pickers.
#[derive(Debug)]
struct Period {
    opens: (adw::ComboRow, Rc<Choices<u16>>),
    closes: (adw::ComboRow, Rc<Choices<u16>>),
}

/// One day's controls.
#[derive(Debug)]
struct Day {
    state: (adw::ComboRow, Rc<Choices<DayState>>),
    periods: Vec<Period>,
    error: gtk::Label,
}

/// One service's or question's controls.
#[derive(Debug)]
struct Item {
    first: (adw::EntryRow, Rc<Echoed>),
    second: (adw::EntryRow, Rc<Echoed>),
    on: adw::SwitchRow,
    off_hint: gtk::Label,
    error: gtk::Label,
}

/// The controls step 4 shows.
#[derive(Debug)]
pub(super) struct View {
    root: gtk::Box,
    drawn: Shared,
    draft_note: gtk::Label,
    timezone: (adw::ComboRow, Rc<Choices<String>>),
    address: Vec<AddressField>,
    address_error: gtk::Label,
    website: Option<(adw::EntryRow, Rc<Echoed>, gtk::Button)>,
    hours_notice: gtk::Label,
    days: Vec<Day>,
    services: Vec<Item>,
    faqs: Vec<Item>,
    save_error: gtk::Label,
    saved: gtk::Label,
    save: gtk::Button,
    save_and_continue: gtk::Button,
}

impl View {
    #[allow(clippy::too_many_lines)]
    pub(super) fn build(page: &SetupPage, signed_in: &SignedIn) -> Self {
        let step = &signed_in.setup.callers;
        let drawn: Shared = Rc::new(RefCell::new(Drawn::default()));
        let root = column();
        root.append(&note(
            setup_text::setup_callers_intro(lang()),
            "setup_callers_intro",
            false,
        ));
        let draft_note = note(
            setup_text::setup_callers_draft_note(lang()),
            "setup_callers_draft_note",
            true,
        );
        root.append(&draft_note);

        // The time zone.
        let zone_group = group(
            setup_text::setup_business_timezone_label(lang()),
            "setup_callers_timezone_group",
        );
        zone_group.set_description(Some(setup_text::setup_callers_timezone_description(lang())));
        let timezone = picker(
            page,
            setup_text::setup_business_timezone_label(lang()),
            "setup_callers_timezone",
            |zone| event(CallersEvent::SetTimezone(zone)),
        );
        zone_group.add(&timezone.0);
        root.append(&zone_group);

        // The address.
        let address_group = group(
            setup_text::setup_callers_address_header(lang()),
            "setup_callers_address_group",
        );
        let parts: [AddressPart; 5] = [
            (
                setup_text::setup_business_street_label(lang()),
                "setup_callers_address_line1",
                |address| &address.line1,
                |address, value| address.line1 = value,
            ),
            (
                setup_text::setup_business_city_label(lang()),
                "setup_callers_address_city",
                |address| &address.city,
                |address, value| address.city = value,
            ),
            (
                setup_text::setup_callers_address_region(lang()),
                "setup_callers_address_region",
                |address| &address.region,
                |address, value| address.region = value,
            ),
            (
                setup_text::setup_callers_address_postal(lang()),
                "setup_callers_address_postal",
                |address| &address.postal_code,
                |address, value| address.postal_code = value,
            ),
            (
                setup_text::setup_callers_address_country(lang()),
                "setup_callers_address_country",
                |address| &address.country,
                |address, value| address.country = value,
            ),
        ];
        let address = parts
            .into_iter()
            .map(|(title, name, get, set)| {
                let (row, echo) = entry(
                    page,
                    title,
                    name,
                    Self::item_edit(
                        &drawn,
                        |drawn: &Drawn| drawn.address.clone(),
                        set,
                        |address| event(CallersEvent::SetAddress(address)),
                    ),
                );
                address_group.add(&row);
                AddressField { row, echo, get }
            })
            .collect();
        root.append(&address_group);
        root.append(&note(
            setup_text::setup_callers_address_country_hint(lang()),
            "setup_callers_address_country_hint",
            true,
        ));
        let address_error = error_line("setup_callers_address_error");
        root.append(&address_error);

        // The hours.
        let hours_group = group(
            setup_text::setup_callers_hours_header(lang()),
            "setup_callers_hours_group",
        );
        hours_group.set_description(Some(setup_text::setup_callers_hours_description(lang())));
        root.append(&hours_group);
        let website = if step.hours_draft_pending {
            root.append(&note(
                setup_text::setup_callers_hours_draft_note(lang()),
                "setup_callers_hours_draft_note",
                false,
            ));
            let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            buttons.append(&action(
                page,
                setup_text::setup_callers_use_hours(lang()),
                "setup_callers_use_hours",
                &["suggested-action"],
                || event(CallersEvent::UseDraftHours),
            ));
            buttons.append(&action(
                page,
                setup_text::setup_callers_discard_hours(lang()),
                "setup_callers_discard_hours",
                &[],
                || event(CallersEvent::DiscardDraftHours),
            ));
            root.append(&buttons);
            None
        } else {
            let (row, echo) = entry(
                page,
                setup_text::setup_business_website_label(lang()),
                "setup_callers_website",
                |value| event(CallersEvent::SetWebsite(value)),
            );
            row.set_input_purpose(gtk::InputPurpose::Url);
            let website_group = adw::PreferencesGroup::new();
            website_group.add(&row);
            root.append(&website_group);
            let fill = action(
                page,
                setup_text::setup_callers_fill_from_website(lang()),
                "setup_callers_fill_hours",
                &["pill"],
                || event(CallersEvent::FillHoursFromWebsite),
            );
            root.append(&fill);
            Some((row, echo, fill))
        };
        let hours_notice = note("", "setup_callers_hours_notice", true);
        root.append(&hours_notice);
        let days = Weekday::ALL
            .iter()
            .zip(step.hours.iter())
            .map(|(day, draft)| Self::day(page, &drawn, &hours_group, &root, *day, draft))
            .collect();

        // The services.
        let services_group = group(
            setup_text::setup_callers_services_header(lang()),
            "setup_callers_services_group",
        );
        services_group
            .set_description(Some(setup_text::setup_callers_services_description(lang())));
        root.append(&services_group);
        if step.services.is_empty() {
            root.append(&note(
                setup_text::setup_callers_no_services(lang()),
                "setup_callers_no_services",
                true,
            ));
        }
        let services = (0..step.services.len())
            .map(|index| Self::service(page, &drawn, &root, index))
            .collect();
        if step.services.len() < limit::SERVICES {
            root.append(&action(
                page,
                setup_text::setup_callers_add_service(lang()),
                "setup_callers_add_service",
                &[],
                || event(CallersEvent::AddService),
            ));
        }

        // The questions.
        let faqs_group = group(
            setup_text::setup_callers_faqs_header(lang()),
            "setup_callers_faqs_group",
        );
        faqs_group.set_description(Some(setup_text::setup_callers_faqs_description(lang())));
        root.append(&faqs_group);
        if step.faqs.is_empty() {
            root.append(&note(
                setup_text::setup_callers_no_faqs(lang()),
                "setup_callers_no_faqs",
                true,
            ));
        }
        let faqs = (0..step.faqs.len())
            .map(|index| Self::faq(page, &drawn, &root, index))
            .collect();
        if step.faqs.len() < limit::FAQS {
            root.append(&action(
                page,
                setup_text::setup_callers_add_faq(lang()),
                "setup_callers_add_faq",
                &[],
                || event(CallersEvent::AddFaq),
            ));
        }

        let save_error = error_line("setup_callers_save_error");
        let saved = note(setup_text::setup_saved(lang()), "setup_callers_saved", true);
        root.append(&save_error);
        root.append(&saved);
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let save = action(
            page,
            setup_text::setup_save(lang()),
            "setup_callers_save",
            &["pill"],
            || event(CallersEvent::Save),
        );
        let save_and_continue = primary(
            page,
            setup_text::setup_save_and_continue(lang()),
            "setup_callers_save_and_continue",
            || event(CallersEvent::SaveAndContinue),
        );
        buttons.append(&save);
        buttons.append(&save_and_continue);
        root.append(&buttons);

        Self {
            root,
            drawn,
            draft_note,
            timezone,
            address,
            address_error,
            website,
            hours_notice,
            days,
            services,
            faqs,
            save_error,
            saved,
            save,
            save_and_continue,
        }
    }

    /// One day: its state, and when open its periods, with a way to add one
    /// and to take each away.
    fn day(
        page: &SetupPage,
        drawn: &Shared,
        group: &adw::PreferencesGroup,
        root: &gtk::Box,
        day: Weekday,
        draft: &DayDraft,
    ) -> Day {
        let key = day.key();
        let state = picker(
            page,
            day_name(day),
            &format!("setup_callers_day_{key}"),
            move |state| event(CallersEvent::SetDayState(day, state)),
        );
        group.add(&state.0);
        let index = Weekday::ALL
            .iter()
            .position(|each| *each == day)
            .unwrap_or_default();
        let periods = if draft.state == DayState::Open {
            (0..draft.intervals.len())
                .map(|place| {
                    let interval = move |drawn: &Drawn| drawn.hours[index].intervals[place];
                    let opens = picker(
                        page,
                        setup_text::setup_callers_opens(lang()),
                        &format!("setup_callers_{key}_{place}_opens"),
                        Self::period_edit(drawn, interval, day, place, |interval, minutes| {
                            interval.open = minutes;
                        }),
                    );
                    let closes = picker(
                        page,
                        setup_text::setup_callers_closes(lang()),
                        &format!("setup_callers_{key}_{place}_closes"),
                        Self::period_edit(drawn, interval, day, place, |interval, minutes| {
                            interval.close = minutes;
                        }),
                    );
                    let label = format!(
                        "{}, {}",
                        day_name(day),
                        setup_text::setup_callers_period_label(
                            lang(),
                            i64::try_from(place + 1).unwrap_or(i64::MAX)
                        )
                    );
                    opens.0.set_subtitle(&label);
                    group.add(&opens.0);
                    group.add(&closes.0);
                    if draft.intervals.len() > 1 {
                        let remove = crate::pages::shared::icon_button(
                            "list-remove-symbolic",
                            setup_text::setup_callers_remove_period(lang()),
                        );
                        remove.set_widget_name(&format!("setup_callers_{key}_{place}_remove"));
                        crate::pages::on_click(&remove, page, move || {
                            event(CallersEvent::RemovePeriod(day, place))
                        });
                        closes.0.add_suffix(&remove);
                    }
                    Period { opens, closes }
                })
                .collect()
        } else {
            Vec::new()
        };
        if draft.state == DayState::Open && draft.intervals.len() < limit::INTERVALS_PER_DAY {
            let add = crate::pages::shared::icon_button(
                "list-add-symbolic",
                setup_text::setup_callers_add_period(lang()),
            );
            add.set_widget_name(&format!("setup_callers_{key}_add_period"));
            crate::pages::on_click(&add, page, move || event(CallersEvent::AddPeriod(day)));
            state.0.add_suffix(&add);
        }
        let error = error_line(&format!("setup_callers_{key}_error"));
        root.append(&error);
        Day {
            state,
            periods,
            error,
        }
    }

    fn period_edit(
        drawn: &Shared,
        interval: impl Fn(&Drawn) -> Interval + 'static,
        day: Weekday,
        place: usize,
        change: fn(&mut Interval, u16),
    ) -> impl Fn(u16) -> district_core::Event + 'static {
        let drawn = Rc::downgrade(drawn);
        move |minutes| {
            let mut current = drawn
                .upgrade()
                .map(|drawn| interval(&drawn.borrow()))
                .expect("the step's rows outlive its view");
            change(&mut current, minutes);
            event(CallersEvent::SetPeriod(day, place, current))
        }
    }

    /// One service: its name, its price, whether the receptionist uses it, and
    /// a way to take it away.
    fn service(page: &SetupPage, drawn: &Shared, root: &gtk::Box, index: usize) -> Item {
        let send = move |service| event(CallersEvent::SetService(index, service));
        let pick = move |drawn: &Drawn| drawn.services[index].clone();
        let card = group(
            &setup_text::setup_callers_service_label(
                lang(),
                i64::try_from(index + 1).unwrap_or(i64::MAX),
            ),
            &format!("setup_callers_service_{index}"),
        );
        let first = entry(
            page,
            setup_text::setup_callers_service_name(lang()),
            &format!("setup_callers_service_{index}_name"),
            Self::item_edit(
                drawn,
                pick,
                |service: &mut ServiceDraft, value| service.name = value,
                send,
            ),
        );
        let second = entry(
            page,
            setup_text::setup_callers_service_price(lang()),
            &format!("setup_callers_service_{index}_price"),
            Self::item_edit(
                drawn,
                pick,
                |service: &mut ServiceDraft, value| service.price = value,
                send,
            ),
        );
        let (on, off_hint, error) = Self::item_rest(
            page,
            root,
            &card,
            &format!("setup_callers_service_{index}"),
            Self::item_edit(
                drawn,
                pick,
                |service: &mut ServiceDraft, on| service.enabled = on,
                send,
            ),
            move || event(CallersEvent::RemoveService(index)),
            [&first.0, &second.0],
        );
        Item {
            first,
            second,
            on,
            off_hint,
            error,
        }
    }

    /// One question: its question, its answer, whether the receptionist uses
    /// it, and a way to take it away.
    fn faq(page: &SetupPage, drawn: &Shared, root: &gtk::Box, index: usize) -> Item {
        let send = move |faq| event(CallersEvent::SetFaq(index, faq));
        let pick = move |drawn: &Drawn| drawn.faqs[index].clone();
        let card = group(
            &setup_text::setup_callers_faq_label(
                lang(),
                i64::try_from(index + 1).unwrap_or(i64::MAX),
            ),
            &format!("setup_callers_faq_{index}"),
        );
        let first = entry(
            page,
            setup_text::setup_callers_faq_question(lang()),
            &format!("setup_callers_faq_{index}_question"),
            Self::item_edit(
                drawn,
                pick,
                |faq: &mut FaqDraft, value| faq.question = value,
                send,
            ),
        );
        let second = entry(
            page,
            setup_text::setup_callers_faq_answer(lang()),
            &format!("setup_callers_faq_{index}_answer"),
            Self::item_edit(
                drawn,
                pick,
                |faq: &mut FaqDraft, value| faq.answer = value,
                send,
            ),
        );
        let (on, off_hint, error) = Self::item_rest(
            page,
            root,
            &card,
            &format!("setup_callers_faq_{index}"),
            Self::item_edit(drawn, pick, |faq: &mut FaqDraft, on| faq.enabled = on, send),
            move || event(CallersEvent::RemoveFaq(index)),
            [&first.0, &second.0],
        );
        Item {
            first,
            second,
            on,
            off_hint,
            error,
        }
    }

    fn item_edit<T: 'static, V: 'static>(
        drawn: &Shared,
        pick: impl Fn(&Drawn) -> T + 'static,
        change: fn(&mut T, V),
        send: impl Fn(T) -> district_core::Event + 'static,
    ) -> impl Fn(V) -> district_core::Event + 'static {
        let drawn = Rc::downgrade(drawn);
        move |value| {
            let mut current = drawn
                .upgrade()
                .map(|drawn| pick(&drawn.borrow()))
                .expect("the step's rows outlive its view");
            change(&mut current, value);
            send(current)
        }
    }

    /// A service's or question's switch, its hint, its error and its remove
    /// button, after its two text rows.
    fn item_rest(
        page: &SetupPage,
        root: &gtk::Box,
        card: &adw::PreferencesGroup,
        name: &str,
        switched: impl Fn(bool) -> district_core::Event + 'static,
        remove: impl Fn() -> district_core::Event + 'static,
        rows: [&adw::EntryRow; 2],
    ) -> (adw::SwitchRow, gtk::Label, gtk::Label) {
        for row in rows {
            card.add(row);
        }
        let on = adw::SwitchRow::builder()
            .title(setup_text::setup_callers_use_on_calls(lang()))
            .use_markup(false)
            .name(format!("{name}_on"))
            .build();
        let weak = page.downgrade();
        on.connect_active_notify(move |row| {
            if let Some(page) = weak.upgrade() {
                use crate::pages::Sends;
                page.send(switched(row.is_active()));
            }
        });
        card.add(&on);
        let remove_button = action(
            page,
            setup_text::setup_callers_remove(lang()),
            &format!("{name}_remove"),
            &["flat", "destructive-action"],
            remove,
        );
        card.set_header_suffix(Some(&remove_button));
        root.append(card);
        let off_hint = note(
            setup_text::setup_callers_off_hint(lang()),
            &format!("{name}_off_hint"),
            true,
        );
        root.append(&off_hint);
        let error = error_line(&format!("{name}_error"));
        root.append(&error);
        (on, off_hint, error)
    }

    pub(super) fn root(&self) -> &gtk::Box {
        &self.root
    }

    pub(super) fn draw(&self, signed_in: &SignedIn) {
        let setup = &signed_in.setup;
        let step = &setup.callers;
        self.drawn.replace(Drawn {
            address: step.address.clone(),
            hours: step.hours.to_vec(),
            services: step.services.clone(),
            faqs: step.faqs.clone(),
        });
        let errors = step.show_errors;
        self.draft_note.set_visible(step.has_drafts());
        let (zone_row, zone_choices) = &self.timezone;
        zone_choices.draw(
            zone_row,
            signed_in
                .callers_zones()
                .into_iter()
                .map(|zone| (zone.clone(), zone))
                .collect(),
            Some(&step.timezone),
            || setup_text::setup_callers_timezone_placeholder(lang()).to_owned(),
        );
        for field in &self.address {
            field.echo.draw_text(&field.row, (field.get)(&step.address));
        }
        draw_error(
            &self.address_error,
            (errors && !facts::address_is_valid(&step.address))
                .then(|| setup_text::setup_callers_address_incomplete(lang())),
        );
        if let Some((row, echo, fill)) = &self.website {
            echo.draw_text(row, &step.website_url);
            fill.set_label(if step.reading {
                setup_text::setup_business_reading(lang())
            } else {
                setup_text::setup_callers_fill_from_website(lang())
            });
            fill.set_sensitive(!step.reading && !step.website_url.trim().is_empty());
        }
        crate::pages::draw_line(&self.hours_notice, step.hours_notice.as_deref());
        for (day, draft) in self.days.iter().zip(step.hours.iter()) {
            Self::draw_day(day, draft);
        }
        for (item, service) in self.services.iter().zip(&step.services) {
            Self::draw_item(
                item,
                &service.name,
                &service.price,
                service.enabled,
                (errors && !facts::service_is_valid(service))
                    .then(|| setup_text::setup_callers_service_error(lang())),
            );
        }
        for (item, faq) in self.faqs.iter().zip(&step.faqs) {
            Self::draw_item(
                item,
                &faq.question,
                &faq.answer,
                faq.enabled,
                (errors && !facts::faq_is_valid(faq))
                    .then(|| setup_text::setup_callers_faq_error(lang())),
            );
        }
        let save_error = step.save_error.as_deref().or_else(|| {
            (errors && !step.is_valid()).then(|| setup_text::setup_callers_fix_errors(lang()))
        });
        draw_error(&self.save_error, save_error);
        self.saved.set_visible(step.saved && save_error.is_none());
        let busy = step.saving || step.reading || setup.is_moving();
        self.save.set_sensitive(!busy);
        self.save_and_continue.set_sensitive(!busy);
        self.save.set_label(if step.saving {
            setup_text::setup_saving(lang())
        } else {
            setup_text::setup_save(lang())
        });
    }

    fn draw_day(day: &Day, draft: &DayDraft) {
        let (row, choices) = &day.state;
        choices.draw(row, day_states(), Some(&draft.state), String::new);
        for (period, interval) in day.periods.iter().zip(&draft.intervals) {
            let (opens, opens_choices) = &period.opens;
            opens_choices.draw(opens, times(false), Some(&interval.open), || {
                Interval::text(interval.open)
            });
            let (closes, closes_choices) = &period.closes;
            closes_choices.draw(closes, times(true), Some(&interval.close), || {
                Interval::text(interval.close)
            });
        }
        draw_error(
            &day.error,
            (!facts::day_is_valid(draft)).then(|| setup_text::setup_callers_period_error(lang())),
        );
    }

    fn draw_item(item: &Item, first: &str, second: &str, on: bool, error: Option<&str>) {
        item.first.1.draw_text(&item.first.0, first);
        item.second.1.draw_text(&item.second.0, second);
        if item.on.is_active() != on {
            item.on.set_active(on);
        }
        item.off_hint.set_visible(!on);
        draw_error(&item.error, error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_period_opens_on_the_half_hour_and_may_close_at_midnight() {
        let opens = times(false);
        assert_eq!(
            opens.first().map(|(m, t)| (*m, t.as_str())),
            Some((0, "00:00"))
        );
        assert_eq!(
            opens.last().map(|(m, t)| (*m, t.as_str())),
            Some((1410, "23:30"))
        );
        assert_eq!(opens.len(), 48);
        let closes = times(true);
        assert_eq!(closes.first().map(|(m, _)| *m), Some(30));
        assert_eq!(
            closes.last().map(|(m, t)| (*m, t.as_str())),
            Some((1440, "24:00"))
        );
        assert_eq!(closes.len(), 48);
    }

    #[test]
    fn every_day_and_state_has_a_name() {
        for day in Weekday::ALL {
            assert!(!day_name(day).is_empty());
        }
        let states: Vec<DayState> = day_states().into_iter().map(|(state, _)| state).collect();
        assert_eq!(states, [DayState::NotSet, DayState::Closed, DayState::Open]);
    }

    #[test]
    fn the_shape_counts_the_rows_each_list_holds() {
        let mut step = CallersStep::default();
        let before = shape(&step);
        step.services.push(ServiceDraft::default());
        assert_ne!(shape(&step), before);
        let services = shape(&step);
        step.hours[0].state = DayState::Open;
        step.hours[0].intervals.push(Interval::STANDARD);
        assert_ne!(shape(&step), services);
    }
}
