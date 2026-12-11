// SPDX-FileCopyrightText: Distronode Corporation
//
// SPDX-License-Identifier: Apache-2.0

//! The setup wizard, for the workspace's owner: the web's six steps in the
//! web's order, drawn from the core's [`SetupWizard`] (`SignedIn::setup`),
//! with the iPhone app's words and flow.
//!
//! The core runs it: which step is open, what each saves, and when it moves
//! on. This page draws the step on screen and sends what the owner does. The
//! shell keeps the three moves that mean the same on every step (Finish later,
//! Back and Skip); a step's own primary button is its save, whose shape only
//! the step knows.
//!
//! Buying a number, a calendar sign-in, the email identity and the transfer
//! number open the web's page in the browser. Each time the window is active
//! again after one did, while that step is still on screen, the page tells the
//! core (`SetupEvent::HandOffReturned`), which reads the wizard again and moves
//! on if the page finished the step.
//!
//! While a step's write or a move is on its way, its controls wait, so an edit
//! made in between cannot be left out of what was saved.
//!
//! A step's controls are built for its shape (which parts it shows, and how
//! many rows its lists hold) and drawn in place while the shape stays, so
//! typing is never interrupted by a redraw. A new shape builds them again.

mod business;
mod callers;
mod calls;
mod golive;
mod kit;
mod number;
mod receptionist;

use std::cell::{Cell, OnceCell, RefCell};

use district_core::{
    Event, Route, SetupEvent, SetupHandOff, SetupPhase, SetupWizard, SignedIn, StepPhase,
};
use district_model::{SetupStep, SetupStepState};

use crate::adw;
use crate::adw::prelude::*;
use crate::adw::subclass::prelude::*;
use crate::gtk::{self, glib};
use crate::l10n::{lang, setup_text};
use crate::pages::Sends;
use crate::pages::shared::{draw_line, draw_spinner, failure_text};

thread_local! {
    /// The step that opened one of the web's pages and is not done yet. Kept
    /// outside the page, which goes with its window: a window closed while the
    /// browser is open and opened again still reads the wizard on return.
    static HAND_OFF: Cell<Option<SetupStep>> = const { Cell::new(None) };
    /// The wizard was read again since the window last became active.
    static RETURNED: Cell<bool> = const { Cell::new(false) };
}
use crate::sink::EventSink;

use kit::{action, column, error_line, note, wizard};

/// The step on screen, built for its shape.
#[derive(Debug)]
enum StepView {
    Business(business::View),
    Number(number::View),
    Receptionist(receptionist::View),
    Callers(callers::View),
    Calls(calls::View),
    GoLive(golive::View),
}

impl StepView {
    fn build(page: &SetupPage, step: SetupStep, signed_in: &SignedIn) -> Self {
        match step {
            SetupStep::Business => Self::Business(business::View::build(page, signed_in)),
            SetupStep::Number => Self::Number(number::View::build(page, &signed_in.setup)),
            SetupStep::Receptionist => {
                Self::Receptionist(receptionist::View::build(page, &signed_in.setup))
            }
            SetupStep::Callers => Self::Callers(callers::View::build(page, signed_in)),
            SetupStep::Calls => Self::Calls(calls::View::build(page, &signed_in.setup)),
            SetupStep::Golive => Self::GoLive(golive::View::build(page, &signed_in.setup)),
        }
    }

    fn root(&self) -> &gtk::Box {
        match self {
            Self::Business(view) => view.root(),
            Self::Number(view) => view.root(),
            Self::Receptionist(view) => view.root(),
            Self::Callers(view) => view.root(),
            Self::Calls(view) => view.root(),
            Self::GoLive(view) => view.root(),
        }
    }

    fn draw(&self, signed_in: &SignedIn) {
        match self {
            Self::Business(view) => view.draw(signed_in),
            Self::Number(view) => view.draw(&signed_in.setup),
            Self::Receptionist(view) => view.draw(&signed_in.setup),
            Self::Callers(view) => view.draw(signed_in),
            Self::Calls(view) => view.draw(&signed_in.setup),
            Self::GoLive(view) => view.draw(&signed_in.setup),
        }
    }
}

/// What a step's controls are built for: the step, and the parts and rows it
/// shows. The same shape is drawn in place.
fn shape(step: SetupStep, signed_in: &SignedIn) -> String {
    let wizard = &signed_in.setup;
    let parts = match step {
        SetupStep::Business => business::shape(&wizard.business),
        SetupStep::Number => number::shape(wizard),
        SetupStep::Receptionist => receptionist::shape(&wizard.receptionist),
        SetupStep::Callers => callers::shape(&wizard.callers),
        SetupStep::Calls => calls::shape(&wizard.calls),
        SetupStep::Golive => golive::shape(wizard),
    };
    format!("{}:{parts}", step.as_str())
}

/// A step's read, as its loading line, or its failure with a retry.
fn phase_parts(phase: &StepPhase) -> &'static str {
    match phase {
        StepPhase::Loading => "loading",
        StepPhase::Failed(_) => "failed",
        StepPhase::Ready => "ready",
    }
}

/// The word a step's state is said with, for the progress a screen reader
/// reads out: never only its colour.
fn state_word(wizard: &SetupWizard, step: SetupStep) -> &'static str {
    if wizard.active == Some(step) {
        return setup_text::setup_step_current(lang());
    }
    match wizard.state(step) {
        Some(SetupStepState::Done) => setup_text::setup_step_done(lang()),
        Some(SetupStepState::Skipped) => setup_text::setup_step_skipped(lang()),
        _ => setup_text::setup_step_todo(lang()),
    }
}

/// The CSS class a step's segment is drawn with.
fn state_class(wizard: &SetupWizard, step: SetupStep) -> &'static str {
    if wizard.active == Some(step) {
        return "current";
    }
    match wizard.state(step) {
        Some(SetupStepState::Done) => "done",
        Some(SetupStepState::Skipped) => "skipped",
        _ => "todo",
    }
}

/// The progress, as a screen reader says it: each step's title and state.
fn spoken_progress(wizard: &SetupWizard) -> String {
    SetupStep::ALL
        .iter()
        .map(|step| {
            format!(
                "{}: {}",
                SetupWizard::title(*step),
                state_word(wizard, *step)
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

mod imp {
    use super::*;

    #[derive(Debug)]
    pub struct SetupPage {
        pub stack: gtk::Stack,
        pub loading: gtk::Spinner,
        pub failure: gtk::Label,
        pub ending: adw::StatusPage,
        pub progress: gtk::Box,
        pub segments: Vec<gtk::Box>,
        pub step_of: gtk::Label,
        pub step_title: gtk::Label,
        pub step_description: gtk::Label,
        pub step_body: gtk::Box,
        pub step_error: gtk::Label,
        pub step_error_box: gtk::Box,
        pub back: OnceCell<gtk::Button>,
        pub skip: OnceCell<gtk::Button>,
        pub finish_later: OnceCell<gtk::Button>,
        pub scrolled: gtk::ScrolledWindow,
        /// The step on screen, and the shape it was built for.
        pub(super) view: RefCell<Option<(String, StepView)>>,
        /// The step on screen.
        pub active: Cell<Option<SetupStep>>,
        pub sink: OnceCell<EventSink>,
    }

    impl Default for SetupPage {
        fn default() -> Self {
            let label = |name: &str, classes: &[&str]| {
                let label = note("", name, false);
                for class in classes {
                    label.add_css_class(class);
                }
                label
            };
            Self {
                stack: gtk::Stack::new(),
                loading: gtk::Spinner::builder()
                    .halign(gtk::Align::Center)
                    .name("setup_loading")
                    .build(),
                failure: label("setup_failure", &[]),
                ending: adw::StatusPage::builder()
                    .icon_name("emblem-ok-symbolic")
                    .name("setup_ending")
                    .vexpand(true)
                    .build(),
                progress: gtk::Box::builder()
                    .orientation(gtk::Orientation::Horizontal)
                    .spacing(4)
                    .homogeneous(true)
                    .name("setup_progress")
                    .accessible_role(gtk::AccessibleRole::Img)
                    .build(),
                segments: SetupStep::ALL
                    .iter()
                    .map(|step| {
                        gtk::Box::builder()
                            .css_classes(["setup-segment"])
                            .name(format!("setup_segment_{}", step.as_str()))
                            .build()
                    })
                    .collect(),
                step_of: label("setup_step_of", &["dim-label", "caption"]),
                step_title: label("setup_step_title", &["title-2"]),
                step_description: label("setup_step_description", &["dim-label"]),
                step_body: column(),
                step_error: error_line("setup_step_error"),
                step_error_box: gtk::Box::new(gtk::Orientation::Horizontal, 12),
                back: OnceCell::new(),
                skip: OnceCell::new(),
                finish_later: OnceCell::new(),
                scrolled: gtk::ScrolledWindow::builder()
                    .hscrollbar_policy(gtk::PolicyType::Never)
                    .vexpand(true)
                    .build(),
                view: RefCell::new(None),
                active: Cell::new(None),
                sink: OnceCell::new(),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for SetupPage {
        const NAME: &'static str = "DistrictSetupPage";
        type Type = super::SetupPage;
        type ParentType = adw::Bin;
    }

    impl ObjectImpl for SetupPage {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().build();
        }
    }

    impl WidgetImpl for SetupPage {}
    impl BinImpl for SetupPage {}
}

glib::wrapper! {
    /// See the module documentation.
    pub struct SetupPage(ObjectSubclass<imp::SetupPage>)
        @extends adw::Bin, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Sends for SetupPage {
    fn sink(&self) -> Option<EventSink> {
        self.imp().sink.get().cloned()
    }
}

impl SetupPage {
    /// Hands over the window's sink.
    pub(crate) fn set_sink(&self, sink: EventSink) {
        self.imp().sink.set(sink).ok();
    }

    fn build(&self) {
        let imp = self.imp();
        let page = self;
        let finish_later = action(
            page,
            setup_text::setup_finish_later(lang()),
            "setup_finish_later",
            &["flat"],
            || Event::Navigate(Route::Overview),
        );
        finish_later.set_halign(gtk::Align::End);
        let back = action(
            page,
            setup_text::setup_back(lang()),
            "setup_back",
            &[],
            || wizard(SetupEvent::Back),
        );
        let skip = action(
            page,
            setup_text::setup_skip_step(lang()),
            "setup_skip",
            &["flat"],
            || wizard(SetupEvent::Skip),
        );
        skip.set_hexpand(true);
        skip.set_halign(gtk::Align::End);
        let dismiss = action(
            page,
            crate::l10n::text::common_dismiss_button(lang()),
            "setup_step_error_dismiss",
            &["flat"],
            || wizard(SetupEvent::DismissError),
        );
        imp.step_error.set_hexpand(true);
        imp.step_error_box.append(&imp.step_error);
        imp.step_error_box.append(&dismiss);

        for segment in &imp.segments {
            imp.progress.append(segment);
        }
        let header = column();
        header.set_spacing(6);
        for widget in [
            imp.progress.upcast_ref::<gtk::Widget>(),
            imp.step_of.upcast_ref(),
            imp.step_title.upcast_ref(),
            imp.step_description.upcast_ref(),
        ] {
            header.append(widget);
        }
        let footer = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        footer.append(&back);
        footer.append(&skip);

        let ready = column();
        ready.set_spacing(18);
        for widget in [
            header.upcast_ref::<gtk::Widget>(),
            imp.step_body.upcast_ref(),
            imp.step_error_box.upcast_ref(),
            footer.upcast_ref(),
        ] {
            ready.append(widget);
        }

        let loading = column();
        loading.set_valign(gtk::Align::Center);
        loading.append(&imp.loading);
        loading.append(&note(
            setup_text::setup_loading(lang()),
            "setup_loading_line",
            true,
        ));

        let failed = column();
        failed.append(&imp.failure);
        failed.append(&action(
            page,
            crate::l10n::text::common_try_again(lang()),
            "setup_retry",
            &["pill"],
            || wizard(SetupEvent::Retry),
        ));

        let done = action(
            page,
            setup_text::setup_done(lang()),
            "setup_done",
            &["suggested-action", "pill"],
            || Event::Navigate(Route::Overview),
        );
        done.set_halign(gtk::Align::Center);
        imp.ending.set_child(Some(&done));

        imp.stack.add_named(&loading, Some("loading"));
        imp.stack.add_named(&failed, Some("failed"));
        imp.stack.add_named(&imp.ending, Some("ending"));
        imp.stack.add_named(&ready, Some("ready"));

        let outer = column();
        outer.set_margin_top(18);
        outer.set_margin_bottom(24);
        outer.set_margin_start(12);
        outer.set_margin_end(12);
        outer.append(&finish_later);
        outer.append(&imp.stack);
        let clamp = adw::Clamp::builder()
            .maximum_size(640)
            .child(&outer)
            .build();
        imp.scrolled.set_child(Some(&clamp));
        self.set_child(Some(&imp.scrolled));
        imp.back.set(back).ok();
        imp.skip.set(skip).ok();
        imp.finish_later.set(finish_later).ok();
    }

    /// Opens one of the web's pages, and notes the step it is for, so each
    /// return to the window reads the wizard again until that step is done.
    pub(super) fn hand_off(&self, page: SetupHandOff) {
        HAND_OFF.set(self.imp().active.get());
        RETURNED.set(false);
        self.send(wizard(SetupEvent::OpenHandOff(page)));
    }

    /// The window is active: while a hand-off's step is still on screen, the
    /// core reads the wizard again, once per activation. The window calls
    /// this each time it becomes active.
    pub(crate) fn returned(&self) {
        if HAND_OFF.get().is_some() && !RETURNED.replace(true) {
            self.send(wizard(SetupEvent::HandOffReturned));
        }
    }

    /// The window is no longer active, so its next activation is a new
    /// return (an owner who comes back before the web's page is done and
    /// goes back to it).
    pub(crate) fn away(&self) {
        RETURNED.set(false);
    }

    /// Drops the step on screen, what was typed into it with it, and any
    /// hand-off not yet returned from. The window calls this whenever the
    /// page is not showing.
    pub(crate) fn leave(&self) {
        let imp = self.imp();
        HAND_OFF.set(None);
        if let Some((_, view)) = imp.view.take() {
            imp.step_body.remove(view.root());
        }
    }

    /// Draws the wizard from `signed_in.setup`.
    pub(crate) fn update(&self, signed_in: &SignedIn) {
        let imp = self.imp();
        let wizard = &signed_in.setup;
        if let Some(finish_later) = imp.finish_later.get() {
            let open = matches!(wizard.phase, SetupPhase::Ready | SetupPhase::Loading);
            finish_later.set_visible(open);
            finish_later.set_sensitive(!wizard.is_moving());
        }
        draw_spinner(&imp.loading, wizard.phase == SetupPhase::Loading);
        match &wizard.phase {
            SetupPhase::Loading => imp.stack.set_visible_child_name("loading"),
            SetupPhase::Failed(failure) => {
                imp.failure.set_label(&failure_text(failure));
                imp.stack.set_visible_child_name("failed");
            }
            SetupPhase::Refused(refusal) => {
                imp.ending
                    .set_icon_name(Some("dialog-information-symbolic"));
                imp.ending.set_title(refusal.title());
                imp.ending.set_description(Some(refusal.message()));
                imp.stack.set_visible_child_name("ending");
            }
            SetupPhase::Finished => {
                HAND_OFF.set(None);
                imp.ending.set_icon_name(Some("emblem-ok-symbolic"));
                imp.ending
                    .set_title(setup_text::setup_finished_title(lang()));
                imp.ending
                    .set_description(Some(setup_text::setup_finished_body(lang())));
                imp.stack.set_visible_child_name("ending");
            }
            SetupPhase::Ready => {
                imp.stack.set_visible_child_name("ready");
                self.draw_ready(signed_in);
                return;
            }
        }
        self.leave_step();
    }

    fn leave_step(&self) {
        let imp = self.imp();
        if let Some((_, view)) = imp.view.take() {
            imp.step_body.remove(view.root());
        }
    }

    fn draw_ready(&self, signed_in: &SignedIn) {
        let imp = self.imp();
        let wizard = &signed_in.setup;
        // Ready always names its step: the core sets both together.
        let Some(step) = wizard.active else {
            return;
        };
        let position = SetupWizard::position(step);
        let total = SetupStep::ALL.len();
        for (segment, each) in imp.segments.iter().zip(SetupStep::ALL) {
            for class in ["current", "done", "skipped", "todo"] {
                segment.remove_css_class(class);
            }
            segment.add_css_class(state_class(wizard, each));
        }
        imp.progress
            .update_property(&[gtk::accessible::Property::Label(
                setup_text::setup_progress_label(lang()),
            )]);
        imp.progress
            .update_property(&[gtk::accessible::Property::Description(&spoken_progress(
                wizard,
            ))]);
        let step_of = setup_text::setup_step_of(
            lang(),
            i64::try_from(position + 1).unwrap_or(i64::MAX),
            i64::try_from(total).unwrap_or(i64::MAX),
        );
        imp.step_of.set_label(&step_of);
        imp.step_title.set_label(SetupWizard::title(step));
        imp.step_description
            .set_label(SetupWizard::description(step));
        let error = wizard.step_error.as_ref().map(failure_text);
        draw_line(&imp.step_error, error.as_deref());
        imp.step_error_box.set_visible(error.is_some());
        if let Some(back) = imp.back.get() {
            back.set_visible(wizard.can_go_back());
            back.set_sensitive(!wizard.is_moving());
        }
        if let Some(skip) = imp.skip.get() {
            skip.set_sensitive(!wizard.is_moving());
        }

        imp.active.set(Some(step));
        if HAND_OFF.get().is_some_and(|handed| handed != step) {
            HAND_OFF.set(None);
        }
        // A step's controls wait while its write or a move is on its way, so
        // nothing typed in between is left out of what is saved.
        let busy = wizard.is_moving() || (step == SetupStep::Business && wizard.business.is_busy());
        imp.step_body.set_sensitive(!busy);

        let wanted = shape(step, signed_in);
        let built = imp
            .view
            .borrow()
            .as_ref()
            .is_some_and(|(shape, _)| *shape == wanted);
        if !built {
            let moved = imp
                .view
                .borrow()
                .as_ref()
                .is_none_or(|(shape, _)| !shape.starts_with(&format!("{}:", step.as_str())));
            self.leave_step();
            let view = StepView::build(self, step, signed_in);
            imp.step_body.append(view.root());
            imp.view.replace(Some((wanted, view)));
            // A new step opens at its top, not where the last was scrolled to.
            if moved {
                imp.scrolled.vadjustment().set_value(0.0);
            }
        }
        if let Some((_, view)) = imp.view.borrow().as_ref() {
            view.draw(signed_in);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use district_core::SetupWizard;
    use district_model::SetupResponse;

    fn wizard_on(step: SetupStep, states: &[(SetupStep, &str)]) -> SetupWizard {
        let steps: serde_json::Map<String, serde_json::Value> = states
            .iter()
            .map(|(step, state)| (step.as_str().to_owned(), (*state).into()))
            .collect();
        let data: SetupResponse = serde_json::from_value(serde_json::json!({
            "setupProgress": { "steps": steps },
            "numbersHeld": 0,
        }))
        .expect("a setup answer");
        let mut wizard = SetupWizard::default();
        wizard.phase = SetupPhase::Ready;
        wizard.active = Some(step);
        wizard.data = Some(data);
        wizard
    }

    #[test]
    fn each_step_is_said_in_words_as_well_as_drawn() {
        let wizard = wizard_on(
            SetupStep::Receptionist,
            &[
                (SetupStep::Business, "done"),
                (SetupStep::Number, "skipped"),
                (SetupStep::Callers, "todo"),
            ],
        );
        assert_eq!(state_class(&wizard, SetupStep::Business), "done");
        assert_eq!(state_class(&wizard, SetupStep::Number), "skipped");
        assert_eq!(state_class(&wizard, SetupStep::Receptionist), "current");
        assert_eq!(state_class(&wizard, SetupStep::Callers), "todo");
        assert_eq!(state_class(&wizard, SetupStep::Golive), "todo");
        let spoken = spoken_progress(&wizard);
        assert!(spoken.starts_with(&format!(
            "{}: {}",
            SetupWizard::title(SetupStep::Business),
            setup_text::setup_step_done(lang())
        )));
        assert!(spoken.contains(&format!(
            "{}: {}",
            SetupWizard::title(SetupStep::Number),
            setup_text::setup_step_skipped(lang())
        )));
        assert!(spoken.contains(&format!(
            "{}: {}",
            SetupWizard::title(SetupStep::Receptionist),
            setup_text::setup_step_current(lang())
        )));
        assert!(spoken.ends_with(&format!(
            "{}: {}",
            SetupWizard::title(SetupStep::Golive),
            setup_text::setup_step_todo(lang())
        )));
    }

    #[test]
    fn a_step_read_names_its_phase() {
        assert_eq!(phase_parts(&StepPhase::Loading), "loading");
        assert_eq!(phase_parts(&StepPhase::Ready), "ready");
        assert_eq!(
            phase_parts(&StepPhase::Failed(
                district_core::FailureText::from_api_error(
                    &district_api::ApiError::InvalidRequest("x".to_owned())
                )
            )),
            "failed"
        );
    }
}
