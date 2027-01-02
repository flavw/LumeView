//! Image details with grouped cards, optional section tabs, and collapsible raw AI metadata.
use crate::{i18n::t, icons};
use eframe::egui;
use std::path::PathBuf;

fn value_field(ui: &mut egui::Ui, value: &str) -> egui::text_edit::TextEditOutput {
    let mut read_only = value;
    egui::TextEdit::multiline(&mut read_only)
        .font(egui::TextStyle::Body)
        .desired_width((ui.available_width() - 12.0).max(1.0))
        .desired_rows(3)
        .margin(egui::vec2(6.0, 6.0))
        .show(ui)
}

pub enum Action {
    Copy { text: String, notice: &'static str },
    OpenFolder(PathBuf),
    SaveAiWebp,
    RemoveAiMetadata { in_place: bool },
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    All,
    Image,
    Ai,
    Exif,
}

pub fn display_value<'a>(key: &str, value: &'a str) -> std::borrow::Cow<'a, str> {
    if key == "Transparency" && matches!(value, "Yes" | "No") {
        return t(value).into();
    }
    value.into()
}

fn is_ai_key(key: &str) -> bool {
    key.starts_with("AI generation")
}

fn is_exif_or_extra_key(key: &str) -> bool {
    key.starts_with("EXIF · ") || key.starts_with("PNG · ")
}

fn is_ai_summary_key(key: &str) -> bool {
    matches!(
        key,
        "AI generation · positive"
            | "AI generation · negative"
            | "AI generation · model"
            | "AI generation · loras"
            | "AI generation · params"
    )
}

pub fn show(ui: &mut egui::Ui, rows: &[(String, String)], busy: bool) -> Option<Action> {
    let mut action = None;

    let basic: Vec<&(String, String)> =
        rows.iter().filter(|(k, _)| !is_ai_key(k) && !is_exif_or_extra_key(k)).collect();
    let ai_rows: Vec<&(String, String)> = rows.iter().filter(|(k, _)| is_ai_key(k)).collect();
    let exif_rows: Vec<&(String, String)> = rows.iter().filter(|(k, _)| is_exif_or_extra_key(k)).collect();

    let has_ai = !ai_rows.is_empty();
    let has_exif = !exif_rows.is_empty();

    let tab_id = ui.id().with("information_panel_tab");
    let mut active_tab = ui.data_mut(|d| d.get_temp::<Tab>(tab_id).unwrap_or_default());
    if (active_tab == Tab::Ai && !has_ai) || (active_tab == Tab::Exif && !has_exif) {
        active_tab = Tab::All;
    }

    if has_ai || has_exif {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut active_tab, Tab::All, t("All"));
            ui.selectable_value(&mut active_tab, Tab::Image, t("Image"));
            if has_ai {
                ui.selectable_value(&mut active_tab, Tab::Ai, t("AI generation"));
            }
            if has_exif {
                ui.selectable_value(&mut active_tab, Tab::Exif, format!("{} ({})", t("EXIF"), exif_rows.len()));
            }
        });
        ui.add_space(4.0);
        ui.data_mut(|d| d.insert_temp(tab_id, active_tab));
    }

    let label_color = ui.visuals().weak_text_color();

    // 1. Image & file details card
    if matches!(active_tab, Tab::All | Tab::Image) && !basic.is_empty() {
        egui::Frame::group(ui.style()).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.strong(egui::RichText::new(t("Image")).size(14.5));
            ui.add_space(4.0);
            for (key, value) in &basic {
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(138.0, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.label(egui::RichText::new(t(key)).color(label_color));
                        },
                    );
                    let display = display_value(key, value);
                    let text = if key == "Dimensions" {
                        egui::RichText::new(display.as_ref()).strong()
                    } else {
                        egui::RichText::new(display.as_ref())
                    };
                    ui.add(egui::Label::new(text).wrap().selectable(true));
                    if key == "Dimensions" && ui.small_button(t("Copy")).clicked() {
                        action = Some(Action::Copy { text: value.clone(), notice: "Dimensions copied." });
                    }
                    if key == "File" {
                        if ui.small_button(t("Copy")).clicked() {
                            action = Some(Action::Copy { text: value.clone(), notice: "Path copied." });
                        }
                        if ui.small_button(t("Open folder")).clicked() {
                            let path = PathBuf::from(value);
                            if let Some(parent) = path.parent() {
                                action = Some(Action::OpenFolder(parent.to_path_buf()));
                            }
                        }
                    }
                });
            }
        });
    }

    // 2. AI generation card
    if matches!(active_tab, Tab::All | Tab::Ai) && has_ai {
        ui.add_space(6.0);
        let raw_ai: Vec<&&(String, String)> = ai_rows.iter().filter(|(k, _)| !is_ai_summary_key(k)).collect();
        let has_raw_content = raw_ai.iter().any(|(_, v)| !v.trim().is_empty());

        egui::Frame::group(ui.style()).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.strong(egui::RichText::new(t("AI generation")).size(14.5));
                if has_raw_content
                    && ui
                        .scope(|ui| {
                            ui.spacing_mut().interact_size.y = 28.0;
                            icons::tool_button(ui, "Save WebP with AI parameters (80%)", !busy)
                        })
                        .inner
                {
                    action = Some(Action::SaveAiWebp);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let clicked = ui
                        .scope(|ui| {
                            ui.spacing_mut().interact_size.y = 28.0;
                            icons::tool_button(
                                ui,
                                "Remove AI metadata (copy; Shift+click: original)",
                                !busy,
                            )
                        })
                        .inner;
                    if clicked {
                        let in_place = ui.input(|i| i.modifiers.shift);
                        action = Some(Action::RemoveAiMetadata { in_place });
                    }
                });
            });
            ui.add_space(4.0);

            // Positive and Negative prompt fields
            for &(key, value) in &ai_rows {
                if !matches!(key.as_str(), "AI generation · positive" | "AI generation · negative") {
                    continue;
                }
                ui.horizontal(|ui| {
                    let label = if key == "AI generation · positive" {
                        t("Positive prompt")
                    } else {
                        t("Negative prompt")
                    };
                    ui.strong(format!("{label}:"));
                    if ui
                        .scope(|ui| {
                            ui.spacing_mut().interact_size.y = 26.0;
                            icons::tool_button(ui, "Copy", !value.trim().is_empty())
                        })
                        .inner
                    {
                        action = Some(Action::Copy { text: value.clone(), notice: "AI content copied." });
                    }
                });
                ui.push_id(key, |ui| {
                    value_field(ui, value);
                });
                ui.add_space(4.0);
            }

            // Compact Model / LoRAs / Parameters summary
            let meta_rows: Vec<&(String, String)> = ai_rows
                .iter()
                .copied()
                .filter(|(k, _)| {
                    matches!(k.as_str(), "AI generation · model" | "AI generation · loras" | "AI generation · params")
                })
                .collect();
            if !meta_rows.is_empty() {
                let mut summary_lines = Vec::new();
                for (key, value) in &meta_rows {
                    let label = match key.as_str() {
                        "AI generation · model" => t("Model"),
                        "AI generation · loras" => t("LoRAs"),
                        _ => t("Parameters"),
                    };
                    summary_lines.push(format!("{label}: {value}"));
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(110.0, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.label(egui::RichText::new(label).color(label_color));
                            },
                        );
                        ui.add(egui::Label::new(value.as_str()).wrap().selectable(true));
                    });
                }
                ui.add_space(2.0);
                if ui.small_button(t("Copy")).clicked() {
                    action = Some(Action::Copy {
                        text: summary_lines.join("\n"),
                        notice: "AI content copied.",
                    });
                }
            }

            // Collapsible raw JSON / parameters metadata
            if !raw_ai.is_empty() {
                ui.add_space(4.0);
                let default_open = ai_rows.len() == raw_ai.len();
                egui::CollapsingHeader::new(t("Raw metadata"))
                    .id_salt("ai_raw_metadata")
                    .default_open(default_open)
                    .show(ui, |ui| {
                        for &&(ref key, ref value) in &raw_ai {
                            ui.add_space(2.0);
                            ui.horizontal(|ui| {
                                let label = if key == "AI generation · parameters" {
                                    t("AI Parameters")
                                } else {
                                    t(key)
                                };
                                ui.strong(format!("{label}:"));
                                if ui
                                    .scope(|ui| {
                                        ui.spacing_mut().interact_size.y = 26.0;
                                        icons::tool_button(ui, "Copy", !value.trim().is_empty())
                                    })
                                    .inner
                                {
                                    action = Some(Action::Copy {
                                        text: value.clone(),
                                        notice: "AI content copied.",
                                    });
                                }
                            });
                            ui.push_id(key, |ui| {
                                value_field(ui, value);
                            });
                        }
                    });
            }
        });
    }

    // 3. EXIF & other metadata card
    if matches!(active_tab, Tab::All | Tab::Exif) && has_exif {
        ui.add_space(6.0);
        egui::Frame::group(ui.style()).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let title = format!("{} ({})", t("EXIF"), exif_rows.len());
            let show_entries = |ui: &mut egui::Ui, action: &mut Option<Action>| {
                for &(key, value) in &exif_rows {
                    let long = key == "EXIF · UserComment" || value.contains('\n') || value.len() > 140;
                    if long {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.strong(format!("{}:", t(key)));
                            if ui
                                .scope(|ui| {
                                    ui.spacing_mut().interact_size.y = 26.0;
                                    icons::tool_button(ui, "Copy", !value.trim().is_empty())
                                })
                                .inner
                            {
                                *action = Some(Action::Copy {
                                    text: value.clone(),
                                    notice: "Metadata copied.",
                                });
                            }
                        });
                        ui.push_id(key, |ui| {
                            value_field(ui, value);
                        });
                    } else {
                        ui.horizontal_top(|ui| {
                            ui.allocate_ui_with_layout(
                                egui::vec2(160.0, 0.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    let short_key =
                                        key.strip_prefix("EXIF · ").or_else(|| key.strip_prefix("PNG · ")).unwrap_or(key);
                                    ui.label(egui::RichText::new(short_key).color(label_color));
                                },
                            );
                            ui.add(egui::Label::new(value.as_str()).wrap().selectable(true));
                        });
                    }
                }
            };
            let trash_button = |ui: &mut egui::Ui, action: &mut Option<Action>| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let clicked = ui
                        .scope(|ui| {
                            ui.spacing_mut().interact_size.y = 28.0;
                            icons::tool_button(
                                ui,
                                "Remove AI metadata (copy; Shift+click: original)",
                                !busy,
                            )
                        })
                        .inner;
                    if clicked {
                        let in_place = ui.input(|i| i.modifiers.shift);
                        *action = Some(Action::RemoveAiMetadata { in_place });
                    }
                });
            };
            if active_tab == Tab::Exif || exif_rows.len() <= 10 {
                ui.horizontal(|ui| {
                    ui.strong(egui::RichText::new(title).size(14.5));
                    trash_button(ui, &mut action);
                });
                ui.add_space(4.0);
                show_entries(ui, &mut action);
            } else {
                let id = ui.make_persistent_id("exif_metadata_card");
                let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(
                    ui.ctx(),
                    id,
                    false,
                );
                ui.horizontal(|ui| {
                    state.show_toggle_button(ui, egui::collapsing_header::paint_default_icon);
                    if ui
                        .add(egui::Label::new(egui::RichText::new(title).strong()).sense(egui::Sense::click()))
                        .clicked()
                    {
                        state.toggle(ui);
                    }
                    trash_button(ui, &mut action);
                });
                state.show_body_unindented(ui, |ui| show_entries(ui, &mut action));
            }
        });
    }

    action
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_prompt_wraps_inside_its_field_and_does_not_overlap_the_next_row() {
        let text = format!(
            "{}\n{}",
            "Prompt with many words and image details. ".repeat(80),
            "unbroken_workflow_token".repeat(30)
        );
        for width in [280.0, 760.0] {
            let ctx = egui::Context::default();
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width + 32.0, 900.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.set_width(width);
                        let heading = ui.strong("AI Parameters:").rect;
                        let available = ui.available_width();
                        let output = value_field(ui, &text);
                        assert!(output.response.rect.width() <= available + 1.0);
                        assert!(output.galley.rect.width() <= output.response.rect.width());
                        assert!(output.response.rect.top() >= heading.bottom());
                        assert!(output.galley_pos.y >= output.response.rect.top());
                        assert!(
                            output.galley_pos.y + output.galley.rect.height()
                                <= output.response.rect.bottom() + 1.0
                        );
                        let next = ui.label("Next metadata field").rect;
                        assert!(next.top() >= output.response.rect.bottom());
                    });
                },
            );
        }
    }
}
