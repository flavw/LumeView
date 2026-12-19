//! The search-in-folder dialog (Ctrl+F).

use super::Outcome;
use crate::{app::App, i18n::t};
use eframe::egui;
use std::collections::BTreeSet;

/// State of the search-in-folder dialog.
#[derive(Default)]
pub(crate) struct Search {
    pub(crate) query: String,
    pub(crate) extension: Option<String>,
    pub(crate) min_mb: u64,
}

/// Filters the folder by file name, extension and minimum size, navigating to the clicked match.
pub(super) fn show(app: &mut App, ui: &mut egui::Ui, state: &mut Search) -> Outcome {
    let mut outcome = Outcome::Keep;
    ui.set_width(480.0);
    ui.add(
        egui::TextEdit::singleline(&mut state.query)
            .desired_width(f32::INFINITY)
            .hint_text(t("Part of filename")),
    );
    let extensions: BTreeSet<String> = app
        .document
        .files
        .iter()
        .filter_map(|p| p.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase))
        .collect();
    if extensions.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            if ui.selectable_label(state.extension.is_none(), t("All")).clicked() {
                state.extension = None;
            }
            for ext in &extensions {
                let selected = state.extension.as_deref() == Some(ext.as_str());
                if ui.selectable_label(selected, ext.to_ascii_uppercase()).clicked() {
                    state.extension = Some(ext.clone());
                }
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(t("Size"));
        for (label, mb) in [("All", 0), ("> 1 MB", 1), ("> 5 MB", 5), ("> 10 MB", 10)] {
            let text = if mb == 0 { t(label) } else { label.to_owned() };
            if ui.selectable_label(state.min_mb == mb, text).clicked() {
                state.min_mb = mb;
            }
        }
    });
    let q = state.query.to_lowercase();
    let min_bytes = state.min_mb * 1024 * 1024;
    let matches: Vec<_> = app
        .document
        .files
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            let name_ok =
                q.is_empty() || p.file_name().unwrap_or_default().to_string_lossy().to_lowercase().contains(&q);
            let ext_ok = state.extension.as_deref().is_none_or(|wanted| {
                p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(wanted))
            });
            let size_ok = min_bytes == 0 || std::fs::metadata(p).is_ok_and(|m| m.len() >= min_bytes);
            name_ok && ext_ok && size_ok
        })
        .map(|(n, p)| (n, p.file_name().unwrap_or_default().to_string_lossy().into_owned()))
        .collect();
    egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
        for (n, name) in matches {
            if ui.add_sized([ui.available_width(), 30.0], egui::Button::new(name)).clicked() {
                app.navigate(n as isize - app.document.index as isize);
                outcome = Outcome::Close;
            }
        }
    });
    outcome
}
