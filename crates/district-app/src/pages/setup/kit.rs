// SPDX-FileCopyrightText: Distronode Corporation
//
// SPDX-License-Identifier: Apache-2.0

//! The parts every step of the setup wizard is drawn with: a group with its
//! heading, a sentence, an error line, a button, and what each control sends.

use std::rc::Rc;

use district_core::Event;
use district_core::{SetupEvent, SetupHandOff};

use crate::adw;
use crate::adw::prelude::*;
use crate::gtk::{self, glib};
use crate::pages::reauth::button;
use crate::pages::settings_kit::{Choices, Echoed};
use crate::pages::shared::draw_line;

use super::SetupPage;

/// `event`, as the window's sink takes it.
pub(super) fn wizard(event: SetupEvent) -> Event {
    Event::Setup(event)
}

/// A group of rows under `title`, named `name`.
pub(super) fn group(title: &str, name: &str) -> adw::PreferencesGroup {
    adw::PreferencesGroup::builder()
        .title(glib::markup_escape_text(title).as_str())
        .name(name)
        .build()
}

/// A sentence, dimmed when it is a note under a control.
pub(super) fn note(text: &str, name: &str, dim: bool) -> gtk::Label {
    let label = gtk::Label::builder()
        .label(text)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .xalign(0.0)
        .use_markup(false)
        .name(name)
        .build();
    if dim {
        label.add_css_class("dim-label");
    }
    label
}

/// An error line, hidden until it has something to say.
pub(super) fn error_line(name: &str) -> gtk::Label {
    let label = note("", name, false);
    label.add_css_class("error");
    label.set_visible(false);
    label
}

/// Shows `text` on an error line, or hides it.
pub(super) fn draw_error(label: &gtk::Label, text: Option<&str>) {
    draw_line(label, text);
}

/// A button that sends `event` when clicked.
pub(super) fn action(
    page: &SetupPage,
    label: &str,
    name: &str,
    classes: &[&str],
    event: impl Fn() -> Event + 'static,
) -> gtk::Button {
    let button = button(label, name, classes);
    crate::pages::on_click(&button, page, event);
    button
}

/// A button that opens one of the web's pages, `target`, in the browser.
pub(super) fn hand_off(
    page: &SetupPage,
    label: &str,
    name: &str,
    target: SetupHandOff,
) -> gtk::Button {
    let button = button(label, name, &["pill"]);
    let page = page.downgrade();
    button.connect_clicked(move |_| {
        if let Some(page) = page.upgrade() {
            page.hand_off(target);
        }
    });
    button
}

/// The step's main button: its save, or its move on.
pub(super) fn primary(
    page: &SetupPage,
    label: &str,
    name: &str,
    event: impl Fn() -> Event + 'static,
) -> gtk::Button {
    action(page, label, name, &["suggested-action", "pill"], event)
}

/// A text row that sends `event` of what is typed, against the core's value.
pub(super) fn entry(
    page: &SetupPage,
    title: &str,
    name: &str,
    event: impl Fn(String) -> Event + 'static,
) -> (adw::EntryRow, Rc<Echoed>) {
    let row = adw::EntryRow::builder()
        .title(title)
        .use_markup(false)
        .name(name)
        .build();
    let echoed = Echoed::text(&row, page, event);
    (row, echoed)
}

/// A picker row that sends `event` of what is chosen.
pub(super) fn picker<T: Clone + PartialEq + 'static>(
    page: &SetupPage,
    title: &str,
    name: &str,
    event: impl Fn(T) -> Event + 'static,
) -> (adw::ComboRow, Rc<Choices<T>>) {
    let row = adw::ComboRow::builder()
        .title(title)
        .use_markup(false)
        .name(name)
        .build();
    let choices = Choices::bind(&row, page, event);
    (row, choices)
}

/// A column of a step's parts, spaced as the other pages' forms are.
pub(super) fn column() -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, 12)
}
