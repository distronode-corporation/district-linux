// SPDX-FileCopyrightText: Distronode Corporation
//
// SPDX-License-Identifier: Apache-2.0

//! Step 6, going live: a test call to the owner's mobile, the check that the
//! business line forwards to the District number (where the region has a
//! verifier), what the receptionist will say and when it answers, and Finish.
//!
//! The test call and the forwarding check each place a real call, so each is
//! sent once per click and never repeated (the core's rule).

use std::rc::Rc;

use district_core::{GoLiveEvent, SetupEvent, SetupWizard, TestCallStatus};
use district_model::ForwardingCheckMode;

use crate::adw;
use crate::adw::prelude::*;
use crate::gtk;
use crate::l10n::{lang, setup_text};
use crate::pages::settings_kit::{Choices, Echoed};

use super::SetupPage;
use super::kit::{
    action, column, draw_error, entry, error_line, group, note, picker, primary, wizard,
};

fn event(event: GoLiveEvent) -> district_core::Event {
    wizard(SetupEvent::GoLive(event))
}

/// The ways a line can forward, named.
fn modes() -> Vec<(ForwardingCheckMode, String)> {
    vec![
        (
            ForwardingCheckMode::All,
            setup_text::setup_golive_mode_all(lang()).to_owned(),
        ),
        (
            ForwardingCheckMode::Unanswered,
            setup_text::setup_golive_mode_unanswered(lang()).to_owned(),
        ),
    ]
}

/// Whether the workspace holds a number, whether the check is offered, and
/// whether the summary has landed.
pub(super) fn shape(setup: &SetupWizard) -> String {
    format!(
        "{}:{}:{}",
        setup.numbers_held() > 0,
        setup.golive.check_offered(),
        setup.golive.summary.is_some()
    )
}

/// The test call's controls, when the workspace holds a number.
#[derive(Debug)]
struct TestCall {
    mobile: (adw::EntryRow, Rc<Echoed>),
    mobile_error: gtk::Label,
    call: gtk::Button,
}

/// The forwarding check's controls, when the region has a verifier.
#[derive(Debug)]
struct Check {
    line: (adw::EntryRow, Rc<Echoed>),
    line_error: gtk::Label,
    mode: (adw::ComboRow, Rc<Choices<ForwardingCheckMode>>),
    unanswered: gtk::Label,
    expect: gtk::Label,
    start: gtk::Button,
    error: gtk::Label,
    sentence: gtk::Label,
    attempts: gtk::Label,
}

/// The summary's two rows.
#[derive(Debug)]
struct Summary {
    greeting: adw::ActionRow,
    answers: adw::ActionRow,
}

/// The controls step 6 shows.
#[derive(Debug)]
pub(super) struct View {
    root: gtk::Box,
    test: Option<TestCall>,
    calling: gtk::Label,
    call_failed: gtk::Label,
    check: Option<Check>,
    summary: Option<Summary>,
    finish: gtk::Button,
}

impl View {
    pub(super) fn build(page: &SetupPage, setup: &SetupWizard) -> Self {
        let step = &setup.golive;
        let root = column();

        let test_group = group(
            setup_text::setup_golive_test_header(lang()),
            "setup_golive_test_group",
        );
        test_group.set_description(Some(setup_text::setup_golive_test_description(lang())));
        root.append(&test_group);
        let test = if setup.numbers_held() > 0 {
            let mobile = entry(
                page,
                setup_text::setup_golive_mobile_label(lang()),
                "setup_golive_mobile",
                |value| event(GoLiveEvent::SetMobile(value)),
            );
            mobile.0.set_input_purpose(gtk::InputPurpose::Phone);
            test_group.add(&mobile.0);
            let mobile_error = error_line("setup_golive_mobile_error");
            root.append(&mobile_error);
            let consent = note(
                setup_text::setup_golive_consent_heading(lang()),
                "setup_golive_consent_heading",
                false,
            );
            consent.add_css_class("heading");
            root.append(&consent);
            root.append(&note(
                setup_text::setup_golive_consent_wording(lang()),
                "setup_golive_consent_wording",
                true,
            ));
            let call = action(
                page,
                setup_text::setup_golive_call_me(lang()),
                "setup_golive_call_me",
                &["pill"],
                || event(GoLiveEvent::CallMe),
            );
            root.append(&call);
            Some(TestCall {
                mobile,
                mobile_error,
                call,
            })
        } else {
            root.append(&note(
                setup_text::setup_golive_no_number_yet(lang()),
                "setup_golive_no_number_yet",
                false,
            ));
            None
        };
        let calling = note(
            setup_text::setup_golive_calling(lang()),
            "setup_golive_calling",
            false,
        );
        let call_failed = error_line("setup_golive_call_failed");
        root.append(&calling);
        root.append(&call_failed);

        let check = step.check_offered().then(|| Self::check(page, &root));

        let live = group(
            setup_text::setup_golive_live_header(lang()),
            "setup_golive_live_group",
        );
        let summary = step.summary.as_ref().map(|_| {
            let row = |title: &str, name: &str| {
                let row = adw::ActionRow::builder()
                    .title(title)
                    .use_markup(false)
                    .subtitle_selectable(true)
                    .css_classes(["property"])
                    .name(name)
                    .build();
                live.add(&row);
                row
            };
            Summary {
                greeting: row(
                    setup_text::setup_golive_greeting_label(lang()),
                    "setup_golive_greeting",
                ),
                answers: row(
                    setup_text::setup_golive_answers_label(lang()),
                    "setup_golive_answers",
                ),
            }
        });
        root.append(&live);
        let finish = primary(
            page,
            setup_text::setup_golive_finish(lang()),
            "setup_golive_finish",
            || event(GoLiveEvent::Finish),
        );
        root.append(&finish);
        Self {
            root,
            test,
            calling,
            call_failed,
            check,
            summary,
            finish,
        }
    }

    fn check(page: &SetupPage, root: &gtk::Box) -> Check {
        let keeping = group(
            setup_text::setup_golive_keeping_header(lang()),
            "setup_golive_keeping_group",
        );
        keeping.set_description(Some(setup_text::setup_golive_keeping_description(lang())));
        root.append(&keeping);
        let header = group(
            setup_text::setup_golive_check_header(lang()),
            "setup_golive_check_group",
        );
        header.set_description(Some(setup_text::setup_golive_check_description(lang())));
        let line = entry(
            page,
            setup_text::setup_golive_business_line_label(lang()),
            "setup_golive_business_line",
            |value| event(GoLiveEvent::SetBusinessLine(value)),
        );
        line.0.set_input_purpose(gtk::InputPurpose::Phone);
        let mode = picker(
            page,
            setup_text::setup_golive_mode_label(lang()),
            "setup_golive_mode",
            |mode| event(GoLiveEvent::SetMode(mode)),
        );
        header.add(&line.0);
        header.add(&mode.0);
        root.append(&header);
        let line_error = error_line("setup_golive_business_line_error");
        root.append(&line_error);
        let unanswered = note(
            setup_text::setup_golive_unanswered_note(lang()),
            "setup_golive_unanswered_note",
            true,
        );
        root.append(&unanswered);
        let expect = note("", "setup_golive_expect_call", false);
        root.append(&expect);
        let start = action(
            page,
            setup_text::setup_golive_start_check(lang()),
            "setup_golive_start_check",
            &["pill"],
            || event(GoLiveEvent::StartCheck),
        );
        root.append(&start);
        let error = error_line("setup_golive_check_error");
        let sentence = note("", "setup_golive_check_sentence", false);
        let attempts = note("", "setup_golive_attempts", true);
        root.append(&error);
        root.append(&sentence);
        root.append(&attempts);
        Check {
            line,
            line_error,
            mode,
            unanswered,
            expect,
            start,
            error,
            sentence,
            attempts,
        }
    }

    pub(super) fn root(&self) -> &gtk::Box {
        &self.root
    }

    pub(super) fn draw(&self, setup: &SetupWizard) {
        let step = &setup.golive;
        if let Some(test) = &self.test {
            test.mobile.1.draw_text(&test.mobile.0, &step.mobile);
            draw_error(
                &test.mobile_error,
                step.mobile_error
                    .then(|| setup_text::setup_golive_mobile_error(lang())),
            );
            test.call
                .set_sensitive(!step.calling && !step.mobile.trim().is_empty());
        }
        self.calling
            .set_visible(matches!(step.call_status, Some(TestCallStatus::Calling)));
        let failed = match &step.call_status {
            Some(TestCallStatus::Failed(text)) => Some(text.as_str()),
            _ => None,
        };
        draw_error(&self.call_failed, failed);
        if let Some(check) = &self.check {
            check.line.1.draw_text(&check.line.0, &step.business_line);
            draw_error(
                &check.line_error,
                step.line_error
                    .then(|| setup_text::setup_golive_business_line_error(lang())),
            );
            let mode = step.forwarding_mode();
            check
                .mode
                .1
                .draw(&check.mode.0, modes(), Some(&mode), String::new);
            check
                .unanswered
                .set_visible(mode == ForwardingCheckMode::Unanswered);
            crate::pages::draw_line(
                &check.expect,
                step.expect_call_line().filter(|_| step.polling),
            );
            check.start.set_sensitive(
                !step.starting_check && !step.polling && !step.business_line.trim().is_empty(),
            );
            draw_error(&check.error, step.check_error.as_deref());
            crate::pages::draw_line(
                &check.sentence,
                step.check_sentence().filter(|_| step.check_error.is_none()),
            );
            crate::pages::draw_line(&check.attempts, step.attempts_sentence());
        }
        if let (Some(rows), Some(summary)) = (&self.summary, &step.summary) {
            rows.greeting.set_subtitle(&summary.greeting_line());
            rows.answers.set_subtitle(&summary.answers_line());
        }
        self.finish.set_sensitive(!setup.is_moving());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_ways_of_forwarding_are_offered_by_name() {
        let offered: Vec<ForwardingCheckMode> = modes().into_iter().map(|(mode, _)| mode).collect();
        assert_eq!(
            offered,
            [ForwardingCheckMode::All, ForwardingCheckMode::Unanswered]
        );
    }
}
