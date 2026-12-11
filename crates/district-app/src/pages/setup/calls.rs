// SPDX-FileCopyrightText: Distronode Corporation
//
// SPDX-License-Identifier: Apache-2.0

//! Step 5, how calls are answered: who answers first (and how long the app
//! rings), the transfer number and the calendar the receptionist books into
//! (both set on the web), and caller profiles where the plan offers them.

use std::rc::Rc;

use district_core::{
    SetupCallsEvent, SetupCallsStep, SetupEvent, SetupHandOff, SetupWizard, StepPhase,
};
use district_model::{MAX_APP_RING_SECONDS, MIN_APP_RING_SECONDS};

use crate::adw;
use crate::adw::prelude::*;
use crate::gtk;
use crate::l10n::{lang, setup_text, text};
use crate::pages::settings_kit::{Choices, unlisted};
use crate::pages::shared::failure_text;

use super::kit::{
    action, column, draw_error, error_line, group, hand_off, note, picker, primary, wizard,
};
use super::{SetupPage, phase_parts};

fn event(event: SetupCallsEvent) -> district_core::Event {
    wizard(SetupEvent::Calls(event))
}

const APP_FIRST: &str = "app_first";

/// Who answers, named.
fn mode_label(mode: &str) -> &'static str {
    match mode {
        APP_FIRST => setup_text::setup_calls_app_first(lang()),
        "ai_then_app" => setup_text::setup_calls_ai_then_app(lang()),
        _ => setup_text::setup_calls_ai_first(lang()),
    }
}

/// What each way of answering does.
fn mode_description(mode: &str) -> &'static str {
    match mode {
        APP_FIRST => setup_text::setup_calls_app_first_description(lang()),
        "ai_then_app" => setup_text::setup_calls_ai_then_app_description(lang()),
        _ => setup_text::setup_calls_ai_first_description(lang()),
    }
}

/// The reads' phase, whether caller profiles are offered, and whether the
/// app rings first.
pub(super) fn shape(step: &SetupCallsStep) -> String {
    format!(
        "{}:{}:{}",
        phase_parts(&step.phase),
        step.profiles_offered,
        step.mode == APP_FIRST
    )
}

/// The form, once the step's reads land.
#[derive(Debug)]
struct Form {
    mode: (adw::ComboRow, Rc<Choices<String>>),
    mode_description: gtk::Label,
    ring: Option<adw::SpinRow>,
    answering_saved: gtk::Label,
    save_answering: gtk::Button,
    transfer: gtk::Label,
    bookings: gtk::Label,
    profiles: Option<(adw::SwitchRow, gtk::Label)>,
    error: gtk::Label,
    proceed: gtk::Button,
}

/// The controls step 5 shows.
#[derive(Debug)]
pub(super) struct View {
    root: gtk::Box,
    failure: Option<gtk::Label>,
    form: Option<Form>,
}

impl View {
    pub(super) fn build(page: &SetupPage, setup: &SetupWizard) -> Self {
        let step = &setup.calls;
        let root = column();
        let mut failure = None;
        let mut form = None;
        match &step.phase {
            StepPhase::Loading => {
                root.append(
                    &gtk::Spinner::builder()
                        .spinning(true)
                        .halign(gtk::Align::Start)
                        .name("setup_calls_loading")
                        .build(),
                );
            }
            StepPhase::Failed(_) => {
                let label = error_line("setup_calls_failure");
                root.append(&label);
                root.append(&action(
                    page,
                    text::common_try_again(lang()),
                    "setup_calls_retry",
                    &["pill"],
                    || event(SetupCallsEvent::Retry),
                ));
                failure = Some(label);
            }
            StepPhase::Ready => form = Some(Self::form(page, step, &root)),
        }
        Self {
            root,
            failure,
            form,
        }
    }

    fn form(page: &SetupPage, step: &SetupCallsStep, root: &gtk::Box) -> Form {
        let answer = group(
            setup_text::setup_calls_answer_header(lang()),
            "setup_calls_answer_group",
        );
        answer.set_description(Some(setup_text::setup_calls_answer_description(lang())));
        let mode = picker(
            page,
            setup_text::setup_calls_answer_header(lang()),
            "setup_calls_mode",
            |mode| event(SetupCallsEvent::SetMode(mode)),
        );
        answer.add(&mode.0);
        let ring = (step.mode == APP_FIRST).then(|| {
            let ring = adw::SpinRow::with_range(
                MIN_APP_RING_SECONDS as f64,
                MAX_APP_RING_SECONDS as f64,
                1.0,
            );
            ring.set_title(setup_text::setup_calls_ring_label(lang()));
            ring.set_widget_name("setup_calls_ring");
            let weak = page.downgrade();
            ring.connect_value_notify(move |row| {
                if let Some(page) = weak.upgrade() {
                    use crate::pages::Sends;
                    // A whole number of seconds, inside the range the row allows.
                    page.send(event(SetupCallsEvent::SetRing(row.value().round() as i64)));
                }
            });
            answer.add(&ring);
            ring
        });
        root.append(&answer);
        let mode_description = note("", "setup_calls_mode_description", true);
        root.append(&mode_description);
        if ring.is_some() {
            root.append(&note(
                setup_text::setup_calls_app_needed(lang()),
                "setup_calls_app_needed",
                true,
            ));
        }
        root.append(&note(
            setup_text::setup_calls_keeping_line_note(lang()),
            "setup_calls_keeping_line_note",
            true,
        ));
        let answering_saved = note(setup_text::setup_saved(lang()), "setup_calls_saved", true);
        root.append(&answering_saved);
        let save_answering = action(
            page,
            setup_text::setup_calls_save_answering(lang()),
            "setup_calls_save_answering",
            &["pill"],
            || event(SetupCallsEvent::SaveAnswering),
        );
        root.append(&save_answering);

        let transfer_group = group(
            setup_text::setup_calls_transfer_header(lang()),
            "setup_calls_transfer_group",
        );
        root.append(&transfer_group);
        let transfer = note("", "setup_calls_transfer", false);
        root.append(&transfer);
        root.append(&note(
            setup_text::setup_calls_transfer_where(lang()),
            "setup_calls_transfer_where",
            true,
        ));
        root.append(&hand_off(
            page,
            setup_text::setup_open_skills(lang()),
            "setup_calls_open_skills",
            SetupHandOff::Skills,
        ));

        let bookings_group = group(
            setup_text::setup_calls_bookings_header(lang()),
            "setup_calls_bookings_group",
        );
        root.append(&bookings_group);
        let bookings = note("", "setup_calls_bookings", false);
        root.append(&bookings);
        root.append(&note(
            setup_text::setup_calls_bookings_where(lang()),
            "setup_calls_bookings_where",
            true,
        ));
        root.append(&hand_off(
            page,
            setup_text::setup_open_integrations(lang()),
            "setup_calls_open_integrations",
            SetupHandOff::Integrations,
        ));

        let profiles = step.profiles_offered.then(|| {
            let profiles_group = group(
                setup_text::setup_calls_profiles_header(lang()),
                "setup_calls_profiles_group",
            );
            profiles_group.set_description(Some(setup_text::setup_calls_profiles_body(lang())));
            let switch = adw::SwitchRow::builder()
                .title(setup_text::setup_calls_profiles_toggle(lang()))
                .use_markup(false)
                .name("setup_calls_profiles")
                .build();
            let weak = page.downgrade();
            switch.connect_active_notify(move |row| {
                if let Some(page) = weak.upgrade() {
                    use crate::pages::Sends;
                    page.send(event(SetupCallsEvent::SetProfiles(row.is_active())));
                }
            });
            profiles_group.add(&switch);
            root.append(&profiles_group);
            let state = note("", "setup_calls_profiles_state", true);
            root.append(&state);
            (switch, state)
        });

        let error = error_line("setup_calls_error");
        root.append(&error);
        let proceed = primary(
            page,
            setup_text::setup_continue(lang()),
            "setup_calls_continue",
            || event(SetupCallsEvent::Continue),
        );
        root.append(&proceed);
        Form {
            mode,
            mode_description,
            ring,
            answering_saved,
            save_answering,
            transfer,
            bookings,
            profiles,
            error,
            proceed,
        }
    }

    pub(super) fn root(&self) -> &gtk::Box {
        &self.root
    }

    pub(super) fn draw(&self, setup: &SetupWizard) {
        let step = &setup.calls;
        if let (Some(label), StepPhase::Failed(failure)) = (&self.failure, &step.phase) {
            draw_error(label, Some(&failure_text(failure)));
        }
        let Some(form) = &self.form else {
            return;
        };
        let (row, choices) = &form.mode;
        choices.draw(
            row,
            step.modes()
                .into_iter()
                .map(|mode| (mode.to_owned(), mode_label(mode).to_owned()))
                .collect(),
            Some(&step.mode),
            || unlisted(&step.mode),
        );
        form.mode_description
            .set_label(mode_description(&step.mode));
        if let Some(ring) = &form.ring {
            #[allow(clippy::cast_precision_loss)]
            let seconds = step.ring_seconds as f64;
            if (ring.value() - seconds).abs() > f64::EPSILON {
                ring.set_value(seconds);
            }
            ring.set_subtitle(&setup_text::setup_calls_ring_seconds(
                lang(),
                step.ring_seconds,
            ));
        }
        form.answering_saved
            .set_visible(step.answering_saved && !step.answering_changed());
        form.save_answering
            .set_sensitive(step.answering_changed() && !step.saving_answering && !step.continuing);
        form.save_answering.set_label(if step.saving_answering {
            setup_text::setup_saving(lang())
        } else {
            setup_text::setup_calls_save_answering(lang())
        });
        form.transfer.set_label(&match &step.transfer_number {
            Some(number) => setup_text::setup_calls_transfer_current(lang(), number),
            None => setup_text::setup_calls_transfer_none(lang()).to_owned(),
        });
        form.bookings.set_label(&match step.calendar_name {
            Some(name) => setup_text::setup_calls_bookings_connected(lang(), name),
            None => setup_text::setup_calls_bookings_none(lang()).to_owned(),
        });
        if let Some((switch, state)) = &form.profiles {
            if switch.is_active() != step.profiles_on {
                switch.set_active(step.profiles_on);
            }
            switch.set_sensitive(!step.saving_profiles);
            state.set_label(if step.profiles_on {
                setup_text::setup_calls_profiles_on(lang())
            } else {
                setup_text::setup_calls_profiles_off(lang())
            });
        }
        let error = step.error.as_ref().map(failure_text);
        draw_error(&form.error, error.as_deref());
        let busy = step.continuing || step.saving_answering || setup.is_moving();
        form.proceed.set_sensitive(!busy);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_of_answering_is_named_and_described() {
        for mode in ["ai_first", "app_first", "ai_then_app"] {
            assert!(!mode_label(mode).is_empty());
            assert!(!mode_description(mode).is_empty());
        }
        assert_eq!(mode_label("ai_first"), mode_label("unknown"));
        assert_ne!(mode_label("app_first"), mode_label("ai_then_app"));
    }
}
