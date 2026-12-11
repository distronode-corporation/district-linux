// SPDX-FileCopyrightText: Distronode Corporation
//
// SPDX-License-Identifier: Apache-2.0

//! Step 2, the number.
//!
//! Buying a number charges a card and stays on the web: an owner who holds
//! one keeps it here, and one who holds none opens the setup page in the
//! browser. A number bought there marks the step done, so the wizard moves
//! on by itself when the window is active again. Where calls are answered is
//! the workspace's region, as the web says on the same step.

use district_core::{SetupEvent, SetupWizard};

use crate::adw::prelude::*;
use crate::gtk;
use crate::l10n::{lang, setup_text};

use super::SetupPage;
use super::kit::{column, group, hand_off, note, primary, wizard};

/// The controls step 2 shows.
#[derive(Debug)]
pub(super) struct View {
    root: gtk::Box,
    plan: gtk::Label,
    answered: gtk::Label,
    keep: Option<gtk::Button>,
}

/// Whether the workspace holds a number: the step's two shapes.
pub(super) fn shape(wizard: &SetupWizard) -> String {
    (wizard.numbers_held() > 0).to_string()
}

impl View {
    pub(super) fn build(page: &SetupPage, setup: &SetupWizard) -> Self {
        let root = column();
        let held = setup.numbers_held() > 0;
        let (heading, lead) = if held {
            (
                setup_text::setup_number_title(lang()),
                setup_text::setup_number_have_lead(lang()),
            )
        } else {
            (
                setup_text::setup_number_none_heading(lang()),
                setup_text::setup_number_none_body(lang()),
            )
        };
        let card = group(heading, "setup_number_group");
        let body = column();
        body.append(&note(lead, "setup_number_lead", false));
        let plan = note("", "setup_number_plan", true);
        let answered = note("", "setup_number_answered", true);
        body.append(&plan);
        body.append(&answered);
        let keep = if held {
            let keep = primary(
                page,
                setup_text::setup_number_keep(lang()),
                "setup_number_keep",
                || wizard(SetupEvent::KeepNumber),
            );
            body.append(&keep);
            Some(keep)
        } else {
            let open = hand_off(
                page,
                setup_text::setup_number_open_page(lang()),
                "setup_number_open_page",
                setup.number_hand_off(),
            );
            body.append(&open);
            None
        };
        card.add(&body);
        root.append(&card);
        Self {
            root,
            plan,
            answered,
            keep,
        }
    }

    pub(super) fn root(&self) -> &gtk::Box {
        &self.root
    }

    pub(super) fn draw(&self, setup: &SetupWizard) {
        crate::pages::draw_line(&self.plan, setup.numbers_line());
        crate::pages::draw_line(&self.answered, setup.answered_in());
        if let Some(keep) = &self.keep {
            keep.set_sensitive(!setup.is_moving());
        }
    }
}
