//! Confirmation dialogs: closing while saving, unsaved changes, end of folder and delete.

use super::{Outcome, PendingAction};
use crate::{
    app::{ui::widgets::dialog_file, App},
    i18n::t,
};
use eframe::egui::{self, Color32, Key};
use std::time::Instant;

/// State of the unsaved-changes confirmation.
pub(crate) struct Unsaved {
    /// What to do once the changes are discarded.
    pub(crate) action: Option<PendingAction>,
    pub(crate) cancel_selected: bool,
}

/// State of the delete confirmation.
pub(crate) struct Delete {
    /// Delete permanently instead of moving to the recycle bin.
    pub(crate) permanent: bool,
    pub(crate) cancel_selected: bool,
}

/// State of the incorrect-extension rename prompt.
pub(crate) struct WrongExtension {
    pub(crate) format_name: &'static str,
    pub(crate) new_name: String,
    pub(crate) no_selected: bool,
}

/// Asks whether to wait for a running save or close anyway.
pub(super) fn show_saving(app: &mut App, ui: &mut egui::Ui, close_selected: &mut bool) -> Outcome {
    let ctx = &ui.ctx().clone();
    let mut outcome = Outcome::Keep;
    ui.set_width(440.0);
    ui.horizontal(|ui| {
        ui.spinner();
        ui.label(t("The image is still being saved."));
    });
    ui.label(t("Closing now may interrupt saving and leave a temporary file."));
    let (switch, enter) = ctx.input_mut(|i| {
        (
            i.consume_key(egui::Modifiers::NONE, Key::Tab)
                || i.consume_key(egui::Modifiers::SHIFT, Key::Tab)
                || i.consume_key(egui::Modifiers::NONE, Key::ArrowLeft)
                || i.consume_key(egui::Modifiers::NONE, Key::ArrowRight),
            i.consume_key(egui::Modifiers::NONE, Key::Enter),
        )
    });
    if switch {
        *close_selected = !*close_selected;
    }
    ui.horizontal(|ui| {
        let wait = ui.button(t("Wait"));
        if !*close_selected {
            wait.request_focus();
        }
        if wait.clicked() || (enter && !*close_selected) {
            app.background.saves.wait();
        }
        let close = ui.button(t("Close anyway"));
        if *close_selected {
            close.request_focus();
        }
        if close.clicked() || (enter && *close_selected) {
            app.background.force_close = true;
            outcome = Outcome::Close;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    });
    if app.background.saves.waiting() {
        ui.small(t("The app will close when saving finishes."));
    }
    outcome
}

/// Asks whether to discard unsaved changes and then runs the pending action.
pub(super) fn show_unsaved(app: &mut App, ui: &mut egui::Ui, state: &mut Unsaved) -> Outcome {
    let Unsaved { action, cancel_selected } = state;
    let ctx = &ui.ctx().clone();
    let mut outcome = Outcome::Keep;
    ui.set_width(440.0);
    ui.label(t("This image has unsaved changes. Discard them?"));
    let (tab, enter) = ctx.input_mut(|i| {
        (
            i.consume_key(egui::Modifiers::NONE, Key::Tab) || i.consume_key(egui::Modifiers::SHIFT, Key::Tab),
            i.consume_key(egui::Modifiers::NONE, Key::Enter),
        )
    });
    if tab {
        *cancel_selected = !*cancel_selected;
    }
    ui.horizontal(|ui| {
        let discard = ui.button(t("Discard changes"));
        if !*cancel_selected {
            discard.request_focus();
        }
        if discard.clicked() || (enter && !*cancel_selected) {
            outcome = Outcome::Close;
            app.edits.dirty = false;
            if let Some(action) = action.take() {
                match action {
                    PendingAction::Open(p) => app.open(p),
                    PendingAction::Load(p) => {
                        app.document.index =
                            app.document.files.iter().position(|f| f == &p).unwrap_or(app.document.index);
                        app.request_load(p);
                    }
                    PendingAction::Navigate(delta) => app.navigate(delta),
                    PendingAction::Paste => app.clipboard_paste(ctx),
                    PendingAction::Panorama => app.panorama_dialog(),
                    PendingAction::Delete(permanent) => app.delete(permanent),
                    PendingAction::Close => app.close_program(ctx),
                    PendingAction::Clear => app.clear_display(),
                    PendingAction::NewImage(w, h, color) => app.new_image(ctx, w, h, color),
                    PendingAction::Page(page) => app.show_page(page),
                }
            }
        }
        let cancel = ui.button(t("Cancel"));
        if *cancel_selected {
            cancel.request_focus();
        }
        if cancel.clicked() || (enter && *cancel_selected) {
            outcome = Outcome::Close;
        }
    });
    outcome
}

/// Offers to wrap around the folder, open a sibling folder, open another image or close the app
/// when reaching either end (including CBZ archives).
pub(super) fn show_folder_end(
    app: &mut App,
    ui: &mut egui::Ui,
    selected: &mut usize,
    just_opened: &mut bool,
    at_start: bool,
    neighbor: Option<&std::path::Path>,
) -> Outcome {
    let ctx = &ui.ctx().clone();
    let mut outcome = Outcome::Keep;
    let mut actions: Vec<(&str, usize)> = vec![("Restart", 0)];
    if neighbor.is_some() {
        let label = match (app.document.book.is_some(), at_start) {
            (true, true) => "Open previous file",
            (true, false) => "Open next file",
            (false, true) => "Open previous folder",
            (false, false) => "Open next folder",
        };
        actions.push((label, 1));
    }
    actions.push(("Open another image", 2));
    actions.push(("Close app", 3));
    actions.push(("Cancel", 4));
    let count = actions.len();
    let (next, previous, enter) = if *just_opened {
        // Ignore the navigation key press that opened this dialog on the same frame.
        *just_opened = false;
        (false, false, false)
    } else {
        ctx.input_mut(|i| {
            let next = i.consume_key(egui::Modifiers::NONE, Key::Tab)
                || i.consume_key(egui::Modifiers::NONE, Key::ArrowRight)
                || i.consume_key(egui::Modifiers::NONE, Key::ArrowDown);
            let previous = i.consume_key(egui::Modifiers::SHIFT, Key::Tab)
                || i.consume_key(egui::Modifiers::NONE, Key::ArrowLeft)
                || i.consume_key(egui::Modifiers::NONE, Key::ArrowUp);
            let enter = i.consume_key(egui::Modifiers::NONE, Key::Enter);
            (next, previous, enter)
        })
    };
    if next {
        *selected = (*selected + 1) % count;
    }
    if previous {
        *selected = (*selected + count - 1) % count;
    }
    if *selected >= count {
        *selected = 0;
    }
    ui.set_width(520.0);
    let (heading, body) = if at_start {
        (
            "You have reached the first image in this folder.",
            "Return to the last image or open another image?",
        )
    } else {
        (
            "You have reached the last image in this folder.",
            "Return to the first image or open another image?",
        )
    };
    ui.label(egui::RichText::new(t(heading)).strong().size(17.0));
    ui.label(t(body));
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        for (n, &(label, id)) in actions.iter().enumerate() {
            let button = ui.button(t(label));
            if *selected == n {
                button.request_focus();
            }
            if button.clicked() || (enter && *selected == n) {
                outcome = Outcome::Close;
                match id {
                    0 => {
                        let target = if at_start { app.document.files.len().saturating_sub(1) } else { 0 };
                        app.document.index = target;
                        app.request_load(app.document.files[target].clone());
                        app.slideshow.last_advance = Instant::now();
                    }
                    1 => {
                        if let Some(path) = neighbor {
                            app.open(path.to_path_buf());
                        }
                    }
                    2 => app.choose_open(),
                    3 => app.close_program(ctx),
                    _ => {}
                }
            }
        }
    });
    outcome
}

/// Confirms moving the current file to the recycle bin or deleting it permanently.
pub(super) fn show_delete(app: &mut App, ui: &mut egui::Ui, state: &mut Delete) -> Outcome {
    let Delete { permanent, cancel_selected } = state;
    let ctx = &ui.ctx().clone();
    let mut outcome = Outcome::Keep;
    // Own the two-button keyboard cycle so Tab never escapes this dialog.
    let (tab, enter) = ctx.input_mut(|i| {
        let tab =
            i.consume_key(egui::Modifiers::NONE, Key::Tab) || i.consume_key(egui::Modifiers::SHIFT, Key::Tab);
        let enter = i.consume_key(egui::Modifiers::NONE, Key::Enter);
        (tab, enter)
    });
    if tab {
        *cancel_selected = !*cancel_selected;
    }
    ui.set_width(440.0);
    ui.label(
        egui::RichText::new(t(if *permanent {
            "Permanently delete this file?"
        } else {
            "Move this file to the recycle bin?"
        }))
        .size(18.0)
        .strong(),
    );
    if let Some(p) = &app.document.path {
        dialog_file(ui, p);
    }
    ui.add_space(4.0);
    ui.separator();
    ui.horizontal(|ui| {
        let mut button =
            egui::Button::new(t(if *permanent { "Delete permanently" } else { "Move to recycle bin" }));
        if *permanent {
            button = button.fill(Color32::from_rgb(150, 42, 42));
        }
        let confirm = ui.add(button);
        if !*cancel_selected {
            confirm.request_focus();
        }
        if confirm.clicked() || (enter && !*cancel_selected) {
            app.delete(*permanent);
            outcome = Outcome::Close;
        }
        let cancel = ui.button(t("Cancel"));
        if *cancel_selected {
            cancel.request_focus();
        }
        if cancel.clicked() || (enter && *cancel_selected) {
            outcome = Outcome::Close;
        }
    });
    ui.small(t("Enter: confirm choice · Tab: switch · Esc: cancel"));
    outcome
}

/// Warns that the image has more than 256 colors and offers to open Reduce colors.
pub(super) fn show_palette_too_many_colors(
    app: &mut App,
    ui: &mut egui::Ui,
    no_selected: &mut bool,
) -> Outcome {
    let ctx = &ui.ctx().clone();
    let mut outcome = Outcome::Keep;
    let (switch, enter) = ctx.input_mut(|i| {
        (
            i.consume_key(egui::Modifiers::NONE, Key::Tab)
                || i.consume_key(egui::Modifiers::SHIFT, Key::Tab)
                || i.consume_key(egui::Modifiers::NONE, Key::ArrowLeft)
                || i.consume_key(egui::Modifiers::NONE, Key::ArrowRight),
            i.consume_key(egui::Modifiers::NONE, Key::Enter),
        )
    });
    if switch {
        *no_selected = !*no_selected;
    }
    ui.set_width(440.0);
    ui.label(
        egui::RichText::new(t("The image has more than 256 colors: reduce its colors first."))
            .strong(),
    );
    ui.label(t("Open Reduce colors now?"));
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let reduce = ui.button(t("Reduce colors"));
        if !*no_selected {
            reduce.request_focus();
        }
        if reduce.clicked() || (enter && !*no_selected) {
            app.effect_dialog(crate::effects::Effect::ReduceColors { colors: 256, dither: true });
            outcome = Outcome::Close;
        }
        let no = ui.button(t("No"));
        if *no_selected {
            no.request_focus();
        }
        if no.clicked() || (enter && *no_selected) {
            outcome = Outcome::Close;
        }
    });
    outcome
}

/// Offers to rename the current image file to match its detected format.
pub(super) fn show_wrong_extension(
    app: &mut App,
    ui: &mut egui::Ui,
    state: &mut WrongExtension,
) -> Outcome {
    let ctx = &ui.ctx().clone();
    let mut outcome = Outcome::Keep;
    let (switch, enter) = ctx.input_mut(|i| {
        (
            i.consume_key(egui::Modifiers::NONE, Key::Tab)
                || i.consume_key(egui::Modifiers::SHIFT, Key::Tab)
                || i.consume_key(egui::Modifiers::NONE, Key::ArrowLeft)
                || i.consume_key(egui::Modifiers::NONE, Key::ArrowRight),
            i.consume_key(egui::Modifiers::NONE, Key::Enter),
        )
    });
    if switch {
        state.no_selected = !state.no_selected;
    }
    ui.set_width(440.0);
    if let Some(path) = app.document.path.as_deref() {
        dialog_file(ui, path);
    }
    ui.label(egui::RichText::new(t("This file does not match its extension.")).strong());
    ui.label(format!("{}: {}", t("Detected format"), state.format_name));
    ui.label(format!("{} {}", t("New name:"), state.new_name));
    ui.small(t("Changing the extension does not convert the image format."));
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let rename = ui.button(t("Rename"));
        if !state.no_selected {
            rename.request_focus();
        }
        if rename.clicked() || (enter && !state.no_selected) {
            app.rename(&state.new_name);
            outcome = Outcome::Close;
        }
        let no = ui.button(t("No"));
        if state.no_selected {
            no.request_focus();
        }
        if no.clicked() || (enter && state.no_selected) {
            outcome = Outcome::Close;
        }
    });
    outcome
}

/// Asks whether to reset every setting, shortcut and theme preference back to factory defaults.
pub(super) fn show_reset_defaults(
    app: &mut App,
    ui: &mut egui::Ui,
    cancel_selected: &mut bool,
) -> Outcome {
    let ctx = &ui.ctx().clone();
    let mut outcome = Outcome::Keep;
    let (switch, enter) = ctx.input_mut(|i| {
        (
            i.consume_key(egui::Modifiers::NONE, Key::Tab)
                || i.consume_key(egui::Modifiers::SHIFT, Key::Tab)
                || i.consume_key(egui::Modifiers::NONE, Key::ArrowLeft)
                || i.consume_key(egui::Modifiers::NONE, Key::ArrowRight),
            i.consume_key(egui::Modifiers::NONE, Key::Enter),
        )
    });
    if switch {
        *cancel_selected = !*cancel_selected;
    }
    ui.set_width(440.0);
    ui.label(t("Restore all settings, shortcuts, themes, and preferences to their default values?"));
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let reset = ui.button(t("Reset"));
        if !*cancel_selected {
            reset.request_focus();
        }
        if reset.clicked() || (enter && !*cancel_selected) {
            app.reset_to_defaults(ctx);
            outcome = Outcome::Close;
        }
        let cancel = ui.button(t("Cancel"));
        if *cancel_selected {
            cancel.request_focus();
        }
        if cancel.clicked() || (enter && *cancel_selected) {
            outcome = Outcome::Close;
        }
    });
    outcome
}
