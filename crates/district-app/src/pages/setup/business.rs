// SPDX-FileCopyrightText: Distronode Corporation
//
// SPDX-License-Identifier: Apache-2.0

//! Step 1, the business: a draft read from its website, then its name, what
//! it does, its place, its street, the receptionist's language and the time
//! zone the place implies. The email identity is set on the Skills page.

use std::rc::Rc;

use district_core::setup::places;
use district_core::{BusinessEvent, BusinessNotice, BusinessStep, SetupEvent, SetupHandOff};
use district_core::{SetupLanguage, SignedIn};

use crate::adw;
use crate::adw::prelude::*;
use crate::gtk;
use crate::l10n::{lang, setup_text};
use crate::pages::settings_kit::{Choices, Echoed};

use super::SetupPage;
use super::kit::{
    action, column, draw_error, entry, error_line, group, hand_off, note, picker, primary, wizard,
};

fn event(event: BusinessEvent) -> district_core::Event {
    wizard(SetupEvent::Business(event))
}

/// How the province or state is asked: from a list (Canada, the United
/// States), typed (another country), or not yet (no country chosen).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Listed,
    Typed,
    NotYet,
}

fn asked(step: &BusinessStep) -> Asked {
    if step.subdivisions().is_some() {
        Asked::Listed
    } else if step.country.is_empty() {
        Asked::NotYet
    } else {
        Asked::Typed
    }
}

/// How the province or state is asked.
pub(super) fn shape(step: &BusinessStep) -> String {
    format!("{:?}", asked(step))
}

/// The languages step 1 offers, with their names.
fn languages() -> Vec<(SetupLanguage, String)> {
    SetupLanguage::ALL
        .iter()
        .map(|language| {
            let name = match language {
                SetupLanguage::En => setup_text::setup_business_language_en(lang()),
                SetupLanguage::Fr => setup_text::setup_business_language_fr(lang()),
            };
            (*language, name.to_owned())
        })
        .collect()
}

/// The countries step 1 offers, named in the app's language.
fn countries() -> Vec<(String, String)> {
    places::countries()
        .into_iter()
        .map(|code| (code.to_owned(), places::country_name(code, lang())))
        .collect()
}

/// The province or state control.
#[derive(Debug)]
enum Subdivision {
    Listed(adw::ComboRow, Rc<Choices<String>>),
    Typed(adw::EntryRow, Rc<Echoed>),
}

/// The controls step 1 shows.
#[derive(Debug)]
pub(super) struct View {
    root: gtk::Box,
    website: adw::EntryRow,
    website_echo: Rc<Echoed>,
    read: gtk::Button,
    notice: gtk::Label,
    notice_failed: gtk::Label,
    name: adw::EntryRow,
    name_echo: Rc<Echoed>,
    name_error: gtk::Label,
    what: adw::EntryRow,
    what_echo: Rc<Echoed>,
    what_error: gtk::Label,
    country: adw::ComboRow,
    country_choices: Rc<Choices<String>>,
    country_error: gtk::Label,
    subdivision: Option<Subdivision>,
    subdivision_error: gtk::Label,
    city: adw::EntryRow,
    city_echo: Rc<Echoed>,
    city_error: gtk::Label,
    street: adw::EntryRow,
    street_echo: Rc<Echoed>,
    language: adw::ComboRow,
    language_choices: Rc<Choices<SetupLanguage>>,
    timezone: gtk::Label,
    save_error: gtk::Label,
    save: gtk::Button,
}

impl View {
    pub(super) fn build(page: &SetupPage, signed_in: &SignedIn) -> Self {
        let step = &signed_in.setup.business;
        let root = column();

        let website_group = group(
            setup_text::setup_business_website_heading(lang()),
            "setup_business_website_group",
        );
        website_group.set_description(Some(setup_text::setup_business_website_lead(lang())));
        let (website, website_echo) = entry(
            page,
            setup_text::setup_business_website_label(lang()),
            "setup_business_website",
            |value| event(BusinessEvent::SetWebsite(value)),
        );
        website.set_input_purpose(gtk::InputPurpose::Url);
        website_group.add(&website);
        root.append(&website_group);
        let read = action(
            page,
            setup_text::setup_business_read_website(lang()),
            "setup_business_read",
            &["pill"],
            || event(BusinessEvent::ReadWebsite),
        );
        root.append(&read);
        let notice = note("", "setup_business_notice", false);
        let notice_failed = error_line("setup_business_notice_failed");
        root.append(&notice);
        root.append(&notice_failed);

        let details = group(
            setup_text::setup_business_details_heading(lang()),
            "setup_business_details_group",
        );
        let (name, name_echo) = entry(
            page,
            setup_text::setup_business_name_label(lang()),
            "setup_business_name",
            |value| event(BusinessEvent::SetName(value)),
        );
        let (what, what_echo) = entry(
            page,
            setup_text::setup_business_what_label(lang()),
            "setup_business_what",
            |value| event(BusinessEvent::SetWhat(value)),
        );
        let (country, country_choices) = picker(
            page,
            setup_text::setup_business_country_label(lang()),
            "setup_business_country",
            |code| event(BusinessEvent::ChooseCountry(code)),
        );
        let subdivision = match asked(step) {
            Asked::Listed => {
                let (row, choices) = picker(
                    page,
                    step.subdivision_label(),
                    "setup_business_subdivision",
                    |code| event(BusinessEvent::SetSubdivision(code)),
                );
                Some(Subdivision::Listed(row, choices))
            }
            Asked::Typed => {
                let (row, echo) = entry(
                    page,
                    step.subdivision_label(),
                    "setup_business_subdivision",
                    |value| event(BusinessEvent::SetSubdivision(value)),
                );
                Some(Subdivision::Typed(row, echo))
            }
            Asked::NotYet => None,
        };
        let (city, city_echo) = entry(
            page,
            setup_text::setup_business_city_label(lang()),
            "setup_business_city",
            |value| event(BusinessEvent::SetCity(value)),
        );
        let (street, street_echo) = entry(
            page,
            setup_text::setup_business_street_label(lang()),
            "setup_business_street",
            |value| event(BusinessEvent::SetStreet(value)),
        );
        let (language, language_choices) = picker(
            page,
            setup_text::setup_business_language_label(lang()),
            "setup_business_language",
            |language| event(BusinessEvent::SetLanguage(language)),
        );
        details.add(&name);
        details.add(&what);
        details.add(&country);
        match &subdivision {
            Some(Subdivision::Listed(row, _)) => details.add(row),
            Some(Subdivision::Typed(row, _)) => details.add(row),
            None => {}
        }
        details.add(&city);
        details.add(&street);
        details.add(&language);
        root.append(&details);

        let name_error = error_line("setup_business_name_error");
        let what_error = error_line("setup_business_what_error");
        let country_error = error_line("setup_business_country_error");
        let subdivision_error = error_line("setup_business_subdivision_error");
        let city_error = error_line("setup_business_city_error");
        for label in [
            &name_error,
            &what_error,
            &country_error,
            &subdivision_error,
            &city_error,
        ] {
            root.append(label);
        }
        root.append(&note(
            setup_text::setup_business_street_hint(lang()),
            "setup_business_street_hint",
            true,
        ));
        let zone_heading = note(
            setup_text::setup_business_timezone_label(lang()),
            "setup_business_timezone_heading",
            false,
        );
        zone_heading.add_css_class("heading");
        root.append(&zone_heading);
        let timezone = note("", "setup_business_timezone", true);
        root.append(&timezone);

        let save_error = error_line("setup_business_save_error");
        root.append(&save_error);
        let save = primary(
            page,
            setup_text::setup_save_and_continue(lang()),
            "setup_business_save",
            || event(BusinessEvent::Save),
        );
        root.append(&save);

        let email = group(
            setup_text::setup_business_email_heading(lang()),
            "setup_business_email_group",
        );
        email.set_description(Some(setup_text::setup_business_email_body(lang())));
        root.append(&email);
        root.append(&hand_off(
            page,
            setup_text::setup_open_skills(lang()),
            "setup_business_open_skills",
            SetupHandOff::Skills,
        ));

        Self {
            root,
            website,
            website_echo,
            read,
            notice,
            notice_failed,
            name,
            name_echo,
            name_error,
            what,
            what_echo,
            what_error,
            country,
            country_choices,
            country_error,
            subdivision,
            subdivision_error,
            city,
            city_echo,
            city_error,
            street,
            street_echo,
            language,
            language_choices,
            timezone,
            save_error,
            save,
        }
    }

    pub(super) fn root(&self) -> &gtk::Box {
        &self.root
    }

    pub(super) fn draw(&self, signed_in: &SignedIn) {
        let setup = &signed_in.setup;
        let step = &setup.business;
        let stored = setup.facts();
        self.website_echo
            .draw_text(&self.website, &step.website_url);
        self.read.set_label(if step.reading {
            setup_text::setup_business_reading(lang())
        } else {
            setup_text::setup_business_read_website(lang())
        });
        self.read
            .set_sensitive(!step.is_busy() && !step.website_url.trim().is_empty());
        let (found, failed) = match &step.notice {
            Some(BusinessNotice::Failed(_)) => (None, step.notice.as_ref()),
            Some(_) => (step.notice.as_ref(), None),
            None => (None, None),
        };
        crate::pages::draw_line(&self.notice, found.map(BusinessNotice::message));
        draw_error(
            &self.notice_failed,
            failed.map(BusinessNotice::message).as_deref(),
        );

        self.name_echo.draw_text(&self.name, &step.business_name);
        self.what_echo.draw_text(&self.what, &step.what);
        self.country_choices.draw(
            &self.country,
            countries(),
            Some(&step.country).filter(|code| !code.is_empty()),
            || setup_text::setup_business_country_placeholder(lang()).to_owned(),
        );
        match &self.subdivision {
            Some(Subdivision::Listed(row, choices)) => {
                let list = step.subdivisions().unwrap_or_default();
                row.set_title(step.subdivision_label());
                choices.draw(
                    row,
                    list.iter()
                        .map(|each| (each.code.to_owned(), each.name(lang()).to_owned()))
                        .collect(),
                    Some(&step.subdivision).filter(|code| !code.is_empty()),
                    || setup_text::setup_business_subdivision_placeholder(lang()).to_owned(),
                );
            }
            Some(Subdivision::Typed(row, echo)) => echo.draw_text(row, &step.subdivision),
            None => {}
        }
        self.city_echo.draw_text(&self.city, &step.city);
        self.street_echo.draw_text(&self.street, &step.street);
        self.language_choices.draw(
            &self.language,
            languages(),
            Some(&step.language),
            String::new,
        );
        self.timezone.set_label(&step.timezone_line(stored));

        let errors = step.show_errors;
        draw_error(&self.name_error, step.name_error().filter(|_| errors));
        draw_error(&self.country_error, step.country_error().filter(|_| errors));
        draw_error(
            &self.subdivision_error,
            step.subdivision_error().filter(|_| errors),
        );
        draw_error(&self.city_error, step.city_error().filter(|_| errors));
        draw_error(&self.what_error, step.faqs_full_error(stored).as_deref());
        let save_error = step
            .save_error
            .as_ref()
            .map(crate::pages::shared::failure_text);
        draw_error(&self.save_error, save_error.as_deref());
        self.save
            .set_sensitive(!step.is_busy() && !setup.is_moving());
        self.save.set_label(if step.saving {
            setup_text::setup_saving(lang())
        } else {
            setup_text::setup_save_and_continue(lang())
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_province_is_listed_typed_or_not_asked_yet() {
        let mut step = BusinessStep {
            country: "CA".to_owned(),
            ..BusinessStep::default()
        };
        assert_eq!(shape(&step), "Listed");
        step.country = "US".to_owned();
        assert_eq!(shape(&step), "Listed");
        step.country = "FR".to_owned();
        assert_eq!(shape(&step), "Typed");
        step.country = String::new();
        assert_eq!(shape(&step), "NotYet");
    }

    #[test]
    fn both_languages_and_every_country_are_offered_by_name() {
        let offered: Vec<SetupLanguage> = languages().into_iter().map(|(each, _)| each).collect();
        assert_eq!(offered, SetupLanguage::ALL);
        let listed = countries();
        assert_eq!(listed[0].0, "CA");
        assert_eq!(listed[1].0, "US");
        assert!(
            listed
                .iter()
                .all(|(code, name)| !name.is_empty() && code.len() == 2)
        );
    }
}
