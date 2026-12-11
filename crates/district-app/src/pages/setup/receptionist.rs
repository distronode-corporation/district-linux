// SPDX-FileCopyrightText: Distronode Corporation
//
// SPDX-License-Identifier: Apache-2.0

//! Step 3, the receptionist: its name, what it says when it answers, and its
//! voice where the workspace's options offer voices. An untouched greeting
//! follows the name (the core's rule).

use std::rc::Rc;

use district_core::{ReceptionistEvent, ReceptionistStep, SetupEvent, SetupWizard, StepPhase};
use district_model::PersonaVoiceGroup;

use crate::adw;
use crate::adw::prelude::*;
use crate::gtk;
use crate::l10n::{lang, setup_text, text};
use crate::pages::settings_kit::{Choices, Echoed, unlisted};
use crate::pages::shared::failure_text;

use super::kit::{
    action, column, draw_error, entry, error_line, group, note, picker, primary, wizard,
};
use super::{SetupPage, phase_parts};

fn event(event: ReceptionistEvent) -> district_core::Event {
    wizard(SetupEvent::Receptionist(event))
}

/// The voices, one choice each, named with their group's heading.
fn voices(groups: &[PersonaVoiceGroup]) -> Vec<(String, String)> {
    groups
        .iter()
        .flat_map(|group| {
            group.options.iter().map(move |option| {
                let label = if group.label.trim().is_empty() {
                    option.label.clone()
                } else {
                    format!("{} · {}", group.label, option.label)
                };
                (option.value.clone(), label)
            })
        })
        .collect()
}

/// The read's phase, and whether voices are offered.
pub(super) fn shape(step: &ReceptionistStep) -> String {
    format!(
        "{}:{}",
        phase_parts(&step.phase),
        step.voice_groups.is_empty()
    )
}

/// The form, once the persona is read.
#[derive(Debug)]
struct Form {
    name: adw::EntryRow,
    name_echo: Rc<Echoed>,
    name_error: gtk::Label,
    greeting: adw::EntryRow,
    greeting_echo: Rc<Echoed>,
    greeting_error: gtk::Label,
    disclosure: gtk::Label,
    voice: Option<(adw::ComboRow, Rc<Choices<String>>)>,
    save_error: gtk::Label,
    save: gtk::Button,
}

/// The controls step 3 shows.
#[derive(Debug)]
pub(super) struct View {
    root: gtk::Box,
    failure: Option<gtk::Label>,
    form: Option<Form>,
}

impl View {
    pub(super) fn build(page: &SetupPage, setup: &SetupWizard) -> Self {
        let root = column();
        let step = &setup.receptionist;
        let mut failure = None;
        let mut form = None;
        match &step.phase {
            StepPhase::Loading => {
                let spinner = gtk::Spinner::builder()
                    .spinning(true)
                    .halign(gtk::Align::Start)
                    .name("setup_receptionist_loading")
                    .build();
                root.append(&spinner);
            }
            StepPhase::Failed(_) => {
                let label = error_line("setup_receptionist_failure");
                root.append(&label);
                root.append(&action(
                    page,
                    text::common_try_again(lang()),
                    "setup_receptionist_retry",
                    &["pill"],
                    || event(ReceptionistEvent::Retry),
                ));
                failure = Some(label);
            }
            StepPhase::Ready => {
                let card = group(
                    setup_text::setup_receptionist_title(lang()),
                    "setup_receptionist_group",
                );
                let (name, name_echo) = entry(
                    page,
                    setup_text::setup_receptionist_name_label(lang()),
                    "setup_receptionist_name",
                    |value| event(ReceptionistEvent::SetName(value)),
                );
                let (greeting, greeting_echo) = entry(
                    page,
                    setup_text::setup_receptionist_greeting_label(lang()),
                    "setup_receptionist_greeting",
                    |value| event(ReceptionistEvent::SetGreeting(value)),
                );
                card.add(&name);
                card.add(&greeting);
                let voice = (!step.voice_groups.is_empty()).then(|| {
                    let (row, choices) = picker(
                        page,
                        setup_text::setup_receptionist_voice_label(lang()),
                        "setup_receptionist_voice",
                        |value| event(ReceptionistEvent::SetVoice(value)),
                    );
                    card.add(&row);
                    (row, choices)
                });
                root.append(&card);
                let name_error = error_line("setup_receptionist_name_error");
                let greeting_error = error_line("setup_receptionist_greeting_error");
                root.append(&name_error);
                root.append(&greeting_error);
                root.append(&note(
                    setup_text::setup_receptionist_greeting_hint(lang()),
                    "setup_receptionist_greeting_hint",
                    true,
                ));
                let disclosure = note("", "setup_receptionist_disclosure", true);
                root.append(&disclosure);
                if voice.is_none() {
                    root.append(&note(
                        setup_text::setup_receptionist_voice_elsewhere(lang()),
                        "setup_receptionist_voice_elsewhere",
                        true,
                    ));
                }
                let save_error = error_line("setup_receptionist_save_error");
                root.append(&save_error);
                let save = primary(
                    page,
                    setup_text::setup_save_and_continue(lang()),
                    "setup_receptionist_save",
                    || event(ReceptionistEvent::Save),
                );
                root.append(&save);
                form = Some(Form {
                    name,
                    name_echo,
                    name_error,
                    greeting,
                    greeting_echo,
                    greeting_error,
                    disclosure,
                    voice,
                    save_error,
                    save,
                });
            }
        }
        Self {
            root,
            failure,
            form,
        }
    }

    pub(super) fn root(&self) -> &gtk::Box {
        &self.root
    }

    pub(super) fn draw(&self, setup: &SetupWizard) {
        let step = &setup.receptionist;
        if let (Some(label), StepPhase::Failed(failure)) = (&self.failure, &step.phase) {
            draw_error(label, Some(&failure_text(failure)));
        }
        let Some(form) = &self.form else {
            return;
        };
        form.name_echo.draw_text(&form.name, &step.name);
        form.greeting_echo.draw_text(&form.greeting, &step.greeting);
        let errors = step.show_errors;
        draw_error(&form.name_error, step.name_error().filter(|_| errors));
        draw_error(
            &form.greeting_error,
            step.greeting_error().filter(|_| errors),
        );
        form.disclosure.set_label(setup.disclosure_line());
        if let Some((row, choices)) = &form.voice {
            choices.draw(row, voices(&step.voice_groups), step.voice.as_ref(), || {
                unlisted(step.voice.as_deref().unwrap_or_default())
            });
        }
        let save_error = step.save_error.as_ref().map(failure_text);
        draw_error(&form.save_error, save_error.as_deref());
        form.save.set_sensitive(!step.saving && !setup.is_moving());
        form.save.set_label(if step.saving {
            setup_text::setup_saving(lang())
        } else {
            setup_text::setup_save_and_continue(lang())
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use district_model::PersonaLabelledValue;

    #[test]
    fn a_voice_is_named_with_its_group_when_the_group_has_a_heading() {
        let option = |value: &str, label: &str| PersonaLabelledValue {
            value: value.to_owned(),
            label: label.to_owned(),
        };
        let groups = vec![
            PersonaVoiceGroup {
                label: "English".to_owned(),
                options: vec![option("aura-asteria", "Asteria")],
            },
            PersonaVoiceGroup {
                label: " ".to_owned(),
                options: vec![option("plain", "Plain")],
            },
        ];
        assert_eq!(
            voices(&groups),
            vec![
                ("aura-asteria".to_owned(), "English · Asteria".to_owned()),
                ("plain".to_owned(), "Plain".to_owned()),
            ]
        );
    }
}
