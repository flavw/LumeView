use eframe::egui::{self, Pos2, Sense, Stroke, Vec2};

/// The application icon, the cat artwork at 128 × 128 pixels: the window icon and the logo.
/// Decoded once; the embedded PNG already has the final size.
pub fn cat_icon() -> &'static egui::IconData {
    static ICON: std::sync::OnceLock<egui::IconData> = std::sync::OnceLock::new();
    ICON.get_or_init(|| {
        let im = image::load_from_memory(include_bytes!("../assets/lumeview-cat-128.png"))
            .expect("LumeView icon")
            .into_rgba8();
        egui::IconData { width: im.width(), height: im.height(), rgba: im.into_raw() }
    })
}

const ARROW_SVGS: [(char, &str); 4] = [
    ('←', include_str!("../assets/icons/arrow-left.svg")),
    ('→', include_str!("../assets/icons/arrow-right.svg")),
    ('↑', include_str!("../assets/icons/arrow-up.svg")),
    ('↓', include_str!("../assets/icons/arrow-down.svg")),
];

fn arrow_paths() -> &'static [Vec<PaintPath>] {
    static PATHS: std::sync::OnceLock<Vec<Vec<PaintPath>>> = std::sync::OnceLock::new();
    PATHS.get_or_init(|| ARROW_SVGS.iter().map(|(_, svg)| paint_paths(svg)).collect())
}

pub fn shortcut(ui: &mut egui::Ui, text: &str) {
    let mut segment = String::new();
    for ch in text.chars() {
        if let Some(index) = ARROW_SVGS.iter().position(|(arrow, _)| *arrow == ch) {
            if !segment.is_empty() {
                ui.strong(&segment);
                segment.clear();
            }
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            draw_paths(ui.painter(), rect, &arrow_paths()[index], ui.visuals().text_color());
        } else {
            segment.push(ch);
        }
    }
    if !segment.is_empty() {
        ui.strong(segment);
    }
}

/// Draws a Lucide up or down arrow icon inside `rect`.
pub fn arrow_icon_at(painter: &egui::Painter, rect: egui::Rect, up: bool, color: egui::Color32) {
    let index = if up { 2 } else { 3 };
    draw_paths(painter, rect, &arrow_paths()[index], color);
}

/// Draws a small inline text row, rendering Unicode arrows (`←`, `→`, `↑`, `↓`) as crisp SVGs.
pub fn label_with_arrows(ui: &mut egui::Ui, text: &str, small: bool) {
    if !text.chars().any(|c| matches!(c, '←' | '→' | '↑' | '↓')) {
        if small {
            ui.small(text);
        } else {
            ui.label(text);
        }
        return;
    }
    let size = if small { 11.0 } else { 13.0 };
    let color = if small { ui.visuals().weak_text_color() } else { ui.visuals().text_color() };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let mut segment = String::new();
        for ch in text.chars() {
            if let Some(index) = ARROW_SVGS.iter().position(|(arrow, _)| *arrow == ch) {
                if !segment.is_empty() {
                    let rt = egui::RichText::new(&segment).color(color);
                    ui.label(if small { rt.small() } else { rt });
                    segment.clear();
                }
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
                draw_paths(ui.painter(), rect, &arrow_paths()[index], color);
            } else {
                segment.push(ch);
            }
        }
        if !segment.is_empty() {
            let rt = egui::RichText::new(segment).color(color);
            ui.label(if small { rt.small() } else { rt });
        }
    });
}

/// Small menu item displaying `from`, a crisp small right-arrow SVG, and `to`.
pub fn swap_menu_item(ui: &mut egui::Ui, from: &str, to: &str) -> bool {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let fg = ui.visuals().text_color();
    let from_g = ui.painter().layout_no_wrap(from.to_owned(), font.clone(), fg);
    let to_g = ui.painter().layout_no_wrap(to.to_owned(), font, fg);
    let arrow = 11.0_f32;
    let gap = 5.0_f32;
    let pad = ui.spacing().button_padding;
    let width = (from_g.size().x + gap + arrow + gap + to_g.size().x + pad.x * 2.0).max(ui.available_width());
    let height = from_g.size().y.max(to_g.size().y).max(arrow) + pad.y * 2.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let visuals = ui.style().interact(&response);
    let text_color = if response.hovered() || response.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, visuals.corner_radius, visuals.weak_bg_fill);
        visuals.fg_stroke.color
    } else {
        fg
    };
    let mut x = rect.left() + pad.x;
    let cy = rect.center().y;
    ui.painter().galley(Pos2::new(x, cy - from_g.size().y * 0.5), from_g.clone(), text_color);
    x += from_g.size().x + gap;
    let arrow_rect = egui::Rect::from_center_size(Pos2::new(x + arrow * 0.5, cy), Vec2::splat(arrow));
    draw_paths(ui.painter(), arrow_rect, &arrow_paths()[1], text_color);
    x += arrow + gap;
    ui.painter().galley(Pos2::new(x, cy - to_g.size().y * 0.5), to_g, text_color);
    if response.clicked() {
        ui.close_menu();
        return true;
    }
    false
}

/// Compact button showing the Lucide `arrow-left-right.svg` swap icon.
pub fn swap_button(ui: &mut egui::Ui) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(24.0, 20.0), Sense::click());
    let visuals = ui.style().interact(&response);
    ui.painter().rect(rect, 3.0, visuals.weak_bg_fill, visuals.bg_stroke, egui::StrokeKind::Inside);
    let icon_rect = egui::Rect::from_center_size(rect.center(), Vec2::splat(13.0));
    draw_paths(ui.painter(), icon_rect, ui_icon_paths(UiIcon::Swap), visuals.fg_stroke.color);
    response.on_hover_text(crate::i18n::t("Swap"))
}

#[derive(Clone, Copy)]
enum UiIcon {
    Open,
    Save,
    Trash,
    Copy,
    Paste,
    Undo,
    MoveUp,
    MoveDown,
    Close,
    Previous,
    Next,
    ZoomIn,
    ZoomOut,
    FitWindow,
    Info,
    Preferences,
    Maximize,
    Stop,
    Play,
    Swap,
}

const UI_SVGS: [&str; 20] = [
    include_str!("../assets/icons/folder-open.svg"),
    include_str!("../assets/icons/save.svg"),
    include_str!("../assets/icons/trash.svg"),
    include_str!("../assets/icons/copy.svg"),
    include_str!("../assets/icons/clipboard-paste.svg"),
    include_str!("../assets/icons/undo-2.svg"),
    include_str!("../assets/icons/arrow-up.svg"),
    include_str!("../assets/icons/arrow-down.svg"),
    include_str!("../assets/icons/x.svg"),
    include_str!("../assets/icons/chevron-left.svg"),
    include_str!("../assets/icons/chevron-right.svg"),
    include_str!("../assets/icons/zoom-in.svg"),
    include_str!("../assets/icons/zoom-out.svg"),
    include_str!("../assets/icons/scaling.svg"),
    include_str!("../assets/icons/info.svg"),
    include_str!("../assets/icons/sliders-vertical.svg"),
    include_str!("../assets/icons/maximize.svg"),
    include_str!("../assets/icons/paint-rectangle.svg"),
    include_str!("../assets/icons/play.svg"),
    include_str!("../assets/icons/arrow-left-right.svg"),
];

fn ui_icon_paths(icon: UiIcon) -> &'static [PaintPath] {
    static PATHS: std::sync::OnceLock<Vec<Vec<PaintPath>>> = std::sync::OnceLock::new();
    let all = PATHS.get_or_init(|| UI_SVGS.iter().map(|svg| paint_paths(svg)).collect());
    &all[icon as usize]
}

fn ui_icon_for_label(label: &str) -> Option<UiIcon> {
    Some(match label {
        "Open" => UiIcon::Open,
        "Save" | "Save WebP with AI parameters (80%)" => UiIcon::Save,
        "Move to recycle bin" | "Remove AI metadata" | "Remove AI metadata (copy; Shift+click: original)" => {
            UiIcon::Trash
        }
        "Copy" => UiIcon::Copy,
        "Paste" => UiIcon::Paste,
        "Undo" => UiIcon::Undo,
        "Move up" => UiIcon::MoveUp,
        "Move down" => UiIcon::MoveDown,
        "Remove from list" => UiIcon::Close,
        "Previous" => UiIcon::Previous,
        "Next" => UiIcon::Next,
        "+" => UiIcon::ZoomIn,
        "−" => UiIcon::ZoomOut,
        "Fit to window" => UiIcon::FitWindow,
        "Image information" => UiIcon::Info,
        "Preferences" => UiIcon::Preferences,
        "Fullscreen / window" => UiIcon::Maximize,
        "Stop slideshow" => UiIcon::Stop,
        "1:1" => return None,
        _ => UiIcon::Play,
    })
}

/// Small vector buttons rendered from embedded Lucide SVGs without bitmap assets or icon fonts.
pub fn tool_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> bool {
    let mut clicked = false;
    ui.add_enabled_ui(enabled, |ui| {
        let (r, response) = ui.allocate_exact_size(Vec2::splat(ui.spacing().interact_size.y), Sense::click());
        let v = ui.style().interact(&response);
        let fade = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.12);
        ui.painter().rect_filled(r, 4.0, v.bg_fill.gamma_multiply(0.35 + fade * 0.65));
        if response.has_focus() {
            ui.painter().rect_stroke(r, 4.0, v.bg_stroke, egui::StrokeKind::Inside);
        }
        if let Some(icon) = ui_icon_for_label(label) {
            draw_paths(ui.painter(), r.shrink(r.width() * 0.18), ui_icon_paths(icon), v.fg_stroke.color);
        } else {
            let scale = r.width() / 30.0;
            ui.painter().text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                "1:1",
                egui::FontId::proportional(12.0 * scale),
                v.fg_stroke.color,
            );
        }
        clicked = response.clicked();
        response.on_hover_text(crate::i18n::t(label));
    });
    clicked
}

/// Two opposite arrows, rendered from the embedded Lucide SVG.
pub fn invert_ratio_button(ui: &mut egui::Ui) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(34.0, 28.0), Sense::click());
    let visuals = ui.style().interact(&response);
    ui.painter().rect(rect, 4.0, visuals.bg_fill, visuals.bg_stroke, egui::StrokeKind::Inside);
    let icon_rect = egui::Rect::from_center_size(rect.center(), Vec2::splat(16.0));
    draw_paths(ui.painter(), icon_rect, ui_icon_paths(UiIcon::Swap), visuals.fg_stroke.color);
    response.on_hover_text(crate::i18n::t("Invert aspect ratio"))
}

const PAINT_SVGS: [&str; 17] = [
    include_str!("../assets/icons/paint-brush.svg"),
    include_str!("../assets/icons/paint-bucket.svg"),
    include_str!("../assets/icons/paint-heal.svg"),
    include_str!("../assets/icons/paint-rectangle.svg"),
    include_str!("../assets/icons/paint-ellipse.svg"),
    include_str!("../assets/icons/paint-eyedropper.svg"),
    include_str!("../assets/icons/paint-arrow.svg"),
    include_str!("../assets/icons/paint-clone.svg"),
    include_str!("../assets/icons/paint-line.svg"),
    include_str!("../assets/icons/paint-select.svg"),
    include_str!("../assets/icons/paint-crop.svg"),
    include_str!("../assets/icons/paint-text.svg"),
    include_str!("../assets/icons/paint-hand.svg"),
    include_str!("../assets/icons/paint-remove.svg"),
    include_str!("../assets/icons/paint-dodge.svg"),
    include_str!("../assets/icons/paint-burn.svg"),
    include_str!("../assets/icons/paint-eraser.svg"),
];
struct PaintPath {
    points: Vec<Pos2>,
    filled: bool,
    color: Option<egui::Color32>,
    width: f32,
}
fn svg_attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!("{name}=\"");
    let (index, _) = tag
        .match_indices(&key)
        .find(|(index, _)| *index == 0 || tag.as_bytes()[index - 1].is_ascii_whitespace())?;
    tag[index + key.len()..].split('"').next()
}
fn points(svg: &str) -> Vec<Pos2> {
    svg.split("points=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .split_whitespace()
        .map(|pair| {
            let (x, y) = pair.split_once(',').unwrap();
            Pos2::new(x.parse().unwrap(), y.parse().unwrap())
        })
        .collect()
}
/// Split SVG path data into single-letter commands and number tokens; a sign or second dot starts a new number.
fn svg_path_tokens(data: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut number = String::new();
    for ch in data.chars() {
        if ch.is_ascii_alphabetic() {
            if !number.is_empty() {
                tokens.push(std::mem::take(&mut number));
            }
            tokens.push(ch.to_string());
        } else if ch.is_ascii_digit() || ch == '.' || ch == '-' || ch == '+' {
            if ((ch == '-' || ch == '+') && !number.is_empty()) || (ch == '.' && number.contains('.')) {
                tokens.push(std::mem::take(&mut number));
            }
            number.push(ch);
        } else if !number.is_empty() {
            tokens.push(std::mem::take(&mut number));
        }
    }
    if !number.is_empty() {
        tokens.push(number);
    }
    tokens
}
/// The argument count and values of one `M`, `L`, `H` or `V` segment starting at `index`
/// (`b` is 0 for `H` and `V`), or `None` for another command or a missing or invalid number.
fn svg_path_arguments(tokens: &[String], index: usize, command: char) -> Option<(usize, f32, f32)> {
    let count = match command.to_ascii_uppercase() {
        'M' | 'L' => 2,
        'H' | 'V' => 1,
        _ => return None,
    };
    if index + count > tokens.len() {
        return None;
    }
    let Ok(a) = tokens[index].parse::<f32>() else { return None };
    let b = if count == 2 {
        let Ok(b) = tokens[index + 1].parse::<f32>() else { return None };
        b
    } else {
        0.0
    };
    Some((count, a, b))
}
/// The end point of one segment from `cursor`.
fn svg_path_point(command: char, relative: bool, cursor: Pos2, a: f32, b: f32) -> Pos2 {
    match command.to_ascii_uppercase() {
        'M' | 'L' => {
            if relative {
                cursor + Vec2::new(a, b)
            } else {
                Pos2::new(a, b)
            }
        }
        'H' => Pos2::new(if relative { cursor.x + a } else { a }, cursor.y),
        _ => Pos2::new(cursor.x, if relative { cursor.y + a } else { a }),
    }
}
/// Endpoint-to-center SVG elliptical arc subdivision (W3C SVG 1.1 F.6.5).
#[allow(clippy::too_many_arguments)]
fn svg_arc_points(
    from: Pos2,
    to: Pos2,
    rx: f32,
    ry: f32,
    rotation_deg: f32,
    large_arc: bool,
    sweep: bool,
) -> Vec<Pos2> {
    if (from.x == to.x && from.y == to.y) || rx == 0.0 || ry == 0.0 {
        return vec![to];
    }
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    let (sin_phi, cos_phi) = rotation_deg.to_radians().sin_cos();
    let dx = (from.x - to.x) * 0.5;
    let dy = (from.y - to.y) * 0.5;
    let x1p = cos_phi * dx + sin_phi * dy;
    let y1p = -sin_phi * dx + cos_phi * dy;
    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 {
        let scale = lambda.sqrt();
        rx *= scale;
        ry *= scale;
    }
    let rx2 = rx * rx;
    let ry2 = ry * ry;
    let x1p2 = x1p * x1p;
    let y1p2 = y1p * y1p;
    let denom = rx2 * y1p2 + ry2 * x1p2;
    let num = (rx2 * ry2 - denom).max(0.0);
    let factor = if denom > 0.0 { (num / denom).sqrt() } else { 0.0 };
    let sign = if large_arc == sweep { -1.0 } else { 1.0 };
    let cxp = sign * factor * (rx * y1p / ry);
    let cyp = sign * factor * (-ry * x1p / rx);
    let cx = cos_phi * cxp - sin_phi * cyp + (from.x + to.x) * 0.5;
    let cy = sin_phi * cxp + cos_phi * cyp + (from.y + to.y) * 0.5;

    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    let start = angle(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut delta = angle(
        (x1p - cxp) / rx,
        (y1p - cyp) / ry,
        (-x1p - cxp) / rx,
        (-y1p - cyp) / ry,
    );
    let tau = std::f32::consts::TAU;
    if !sweep && delta > 0.0 {
        delta -= tau;
    } else if sweep && delta < 0.0 {
        delta += tau;
    }
    let steps = ((delta.abs() / (std::f32::consts::PI / 8.0)).ceil() as usize).max(4);
    let mut pts = Vec::with_capacity(steps);
    for i in 1..=steps {
        let (sin_t, cos_t) = (start + delta * (i as f32 / steps as f32)).sin_cos();
        let ex = rx * cos_t;
        let ey = ry * sin_t;
        pts.push(Pos2::new(cos_phi * ex - sin_phi * ey + cx, sin_phi * ex + cos_phi * ey + cy));
    }
    pts
}
/// Subdivides a cubic Bézier curve from `p0` to `p3` with control points `p1`, `p2`.
fn svg_cubic_points(p0: Pos2, p1: Pos2, p2: Pos2, p3: Pos2) -> Vec<Pos2> {
    const STEPS: usize = 8;
    (1..=STEPS)
        .map(|i| {
            let t = i as f32 / STEPS as f32;
            let u = 1.0 - t;
            let (b0, b1, b2, b3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            Pos2::new(
                b0 * p0.x + b1 * p1.x + b2 * p2.x + b3 * p3.x,
                b0 * p0.y + b1 * p1.y + b2 * p2.y + b3 * p3.y,
            )
        })
        .collect()
}
/// Subdivides a quadratic Bézier curve from `p0` to `p2` with control point `p1`.
fn svg_quad_points(p0: Pos2, p1: Pos2, p2: Pos2) -> Vec<Pos2> {
    const STEPS: usize = 6;
    (1..=STEPS)
        .map(|i| {
            let t = i as f32 / STEPS as f32;
            let u = 1.0 - t;
            let (b0, b1, b2) = (u * u, 2.0 * u * t, t * t);
            Pos2::new(b0 * p0.x + b1 * p1.x + b2 * p2.x, b0 * p0.y + b1 * p1.y + b2 * p2.y)
        })
        .collect()
}
/// The line-, arc- and Bézier-based SVG path commands used by icons (absolute and relative).
fn svg_line_paths(data: &str) -> Vec<Vec<Pos2>> {
    let tokens = svg_path_tokens(data);
    let mut result = Vec::new();
    let mut path = Vec::new();
    let mut cursor = Pos2::ZERO;
    let mut last_quad_ctrl: Option<Pos2> = None;
    let mut command = 'M';
    let mut index = 0;
    while index < tokens.len() {
        if tokens[index].len() == 1 && tokens[index].as_bytes()[0].is_ascii_alphabetic() {
            command = tokens[index].chars().next().unwrap();
            index += 1;
            if matches!(command, 'Z' | 'z') {
                if let Some(first) = path.first().copied() {
                    path.push(first);
                    cursor = first;
                }
                if path.len() > 1 {
                    result.push(std::mem::take(&mut path));
                }
                last_quad_ctrl = None;
                continue;
            }
        }
        let relative = command.is_ascii_lowercase();
        let num = |i: usize| tokens.get(i).and_then(|t| t.parse::<f32>().ok());
        if matches!(command, 'A' | 'a') {
            let (Some(rx), Some(ry), Some(rot), Some(large), Some(sweep), Some(ex), Some(ey)) =
                (num(index), num(index + 1), num(index + 2), num(index + 3), num(index + 4), num(index + 5), num(index + 6))
            else {
                return Vec::new();
            };
            let next = if relative { cursor + Vec2::new(ex, ey) } else { Pos2::new(ex, ey) };
            if !next.x.is_finite() || !next.y.is_finite() {
                return Vec::new();
            }
            if path.is_empty() {
                path.push(cursor);
            }
            path.extend(svg_arc_points(cursor, next, rx, ry, rot, large != 0.0, sweep != 0.0));
            cursor = next;
            last_quad_ctrl = None;
            index += 7;
            continue;
        }
        if matches!(command, 'C' | 'c') {
            let (Some(x1), Some(y1), Some(x2), Some(y2), Some(ex), Some(ey)) =
                (num(index), num(index + 1), num(index + 2), num(index + 3), num(index + 4), num(index + 5))
            else {
                return Vec::new();
            };
            let p1 = if relative { cursor + Vec2::new(x1, y1) } else { Pos2::new(x1, y1) };
            let p2 = if relative { cursor + Vec2::new(x2, y2) } else { Pos2::new(x2, y2) };
            let next = if relative { cursor + Vec2::new(ex, ey) } else { Pos2::new(ex, ey) };
            if ![p1.x, p1.y, p2.x, p2.y, next.x, next.y].iter().all(|v| v.is_finite()) {
                return Vec::new();
            }
            if path.is_empty() {
                path.push(cursor);
            }
            path.extend(svg_cubic_points(cursor, p1, p2, next));
            cursor = next;
            last_quad_ctrl = None;
            index += 6;
            continue;
        }
        if matches!(command, 'Q' | 'q') {
            let (Some(x1), Some(y1), Some(ex), Some(ey)) =
                (num(index), num(index + 1), num(index + 2), num(index + 3))
            else {
                return Vec::new();
            };
            let p1 = if relative { cursor + Vec2::new(x1, y1) } else { Pos2::new(x1, y1) };
            let next = if relative { cursor + Vec2::new(ex, ey) } else { Pos2::new(ex, ey) };
            if ![p1.x, p1.y, next.x, next.y].iter().all(|v| v.is_finite()) {
                return Vec::new();
            }
            if path.is_empty() {
                path.push(cursor);
            }
            path.extend(svg_quad_points(cursor, p1, next));
            cursor = next;
            last_quad_ctrl = Some(p1);
            index += 4;
            continue;
        }
        if matches!(command, 'T' | 't') {
            let (Some(ex), Some(ey)) = (num(index), num(index + 1)) else { return Vec::new() };
            let p1 = last_quad_ctrl
                .map(|prev| Pos2::new(2.0 * cursor.x - prev.x, 2.0 * cursor.y - prev.y))
                .unwrap_or(cursor);
            let next = if relative { cursor + Vec2::new(ex, ey) } else { Pos2::new(ex, ey) };
            if ![p1.x, p1.y, next.x, next.y].iter().all(|v| v.is_finite()) {
                return Vec::new();
            }
            if path.is_empty() {
                path.push(cursor);
            }
            path.extend(svg_quad_points(cursor, p1, next));
            cursor = next;
            last_quad_ctrl = Some(p1);
            index += 2;
            continue;
        }
        let Some((count, a, b)) = svg_path_arguments(&tokens, index, command) else { return Vec::new() };
        let next = svg_path_point(command, relative, cursor, a, b);
        if !next.x.is_finite() || !next.y.is_finite() {
            return Vec::new();
        }
        if matches!(command, 'M' | 'm') {
            if path.len() > 1 {
                result.push(std::mem::take(&mut path));
            } else {
                path.clear();
            }
            command = if relative { 'l' } else { 'L' };
        }
        path.push(next);
        cursor = next;
        last_quad_ctrl = None;
        index += count;
    }
    if path.len() > 1 {
        result.push(path);
    }
    result
}
fn svg_rectangle(tag: &str) -> Option<Vec<Pos2>> {
    let value =
        |name, default| svg_attribute(tag, name).and_then(|v| v.parse::<f32>().ok()).unwrap_or(default);
    let x = value("x", 0.0);
    let y = value("y", 0.0);
    let w = value("width", 0.0);
    let h = value("height", 0.0);
    if ![x, y, w, h].iter().all(|v| v.is_finite()) || w <= 0.0 || h <= 0.0 {
        return None;
    }
    let rx = value("rx", value("ry", 0.0)).clamp(0.0, w / 2.0);
    let ry = value("ry", rx).clamp(0.0, h / 2.0);
    let mut outline = Vec::new();
    for (cx, cy, start) in [
        (x + w - rx, y + ry, -90.0_f32),
        (x + w - rx, y + h - ry, 0.0),
        (x + rx, y + h - ry, 90.0),
        (x + rx, y + ry, 180.0),
    ] {
        for step in 0..=6 {
            let angle = (start + step as f32 * 15.0).to_radians();
            outline.push(Pos2::new(cx + rx * angle.cos(), cy + ry * angle.sin()));
        }
    }
    outline.push(outline[0]);
    Some(outline)
}
fn svg_circle(tag: &str) -> Option<Vec<Pos2>> {
    let value =
        |name, default| svg_attribute(tag, name).and_then(|v| v.parse::<f32>().ok()).unwrap_or(default);
    let cx = value("cx", 0.0);
    let cy = value("cy", 0.0);
    let r = value("r", 0.0);
    if ![cx, cy, r].iter().all(|v| v.is_finite()) || r <= 0.0 {
        return None;
    }
    const STEPS: usize = 24;
    Some(
        (0..=STEPS)
            .map(|i| {
                let (sin, cos) = (std::f32::consts::TAU * i as f32 / STEPS as f32).sin_cos();
                Pos2::new(cx + r * cos, cy + r * sin)
            })
            .collect(),
    )
}
fn svg_line(tag: &str) -> Option<Vec<Pos2>> {
    let value = |name| svg_attribute(tag, name).and_then(|v| v.parse::<f32>().ok());
    let (x1, y1, x2, y2) = (value("x1")?, value("y1")?, value("x2")?, value("y2")?);
    if ![x1, y1, x2, y2].iter().all(|v| v.is_finite()) {
        return None;
    }
    Some(vec![Pos2::new(x1, y1), Pos2::new(x2, y2)])
}
fn paint_paths(svg: &str) -> Vec<PaintPath> {
    let root = svg.split('<').find(|tag| tag.split_whitespace().next() == Some("svg")).unwrap_or("");
    let inherited_width =
        svg_attribute(root, "stroke-width").and_then(|v| v.parse::<f32>().ok()).unwrap_or(2.0);
    svg.split('<')
        .filter(|tag| {
            ["polygon ", "polyline ", "path ", "rect ", "circle ", "line "]
                .iter()
                .any(|prefix| tag.starts_with(prefix))
        })
        .flat_map(|tag| {
            let color = tag
                .split("=\"#")
                .nth(1)
                .and_then(|value| value.split('"').next())
                .filter(|value| value.len() == 6)
                .and_then(|value| u32::from_str_radix(value, 16).ok())
                .map(|rgb| egui::Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8));
            let width = tag
                .split("stroke-width=\"")
                .nth(1)
                .and_then(|value| value.split('"').next())
                .and_then(|value| value.parse::<f32>().ok())
                .filter(|width| width.is_finite() && *width > 0.0)
                .unwrap_or(inherited_width);
            let paths = if tag.starts_with("path ") {
                svg_line_paths(svg_attribute(tag, "d").unwrap_or(""))
            } else if tag.starts_with("rect ") {
                svg_rectangle(tag).into_iter().collect()
            } else if tag.starts_with("circle ") {
                svg_circle(tag).into_iter().collect()
            } else if tag.starts_with("line ") {
                svg_line(tag).into_iter().collect()
            } else {
                vec![points(tag)]
            };
            paths.into_iter().map(move |points| PaintPath {
                points,
                filled: tag.starts_with("polygon "),
                color,
                width,
            })
        })
        .collect()
}
fn paint_icon_paths() -> &'static [Vec<PaintPath>] {
    static PATHS: std::sync::OnceLock<Vec<Vec<PaintPath>>> = std::sync::OnceLock::new();
    PATHS.get_or_init(|| PAINT_SVGS.iter().map(|svg| paint_paths(svg)).collect())
}
/// Draws cached embedded SVG paint icon `index` inside `rect` with `fallback_color`.
pub fn paint_icon_at(painter: &egui::Painter, rect: egui::Rect, index: usize, fallback_color: egui::Color32) {
    draw_paths(painter, rect, &paint_icon_paths()[index], fallback_color);
}
/// Draws the Lucide `pipette.svg` cursor icon inside `rect` with `color`.
pub fn pipette_icon_at(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    paint_icon_at(painter, rect, 5, color);
}
fn draw_paths(
    painter: &egui::Painter,
    rect: egui::Rect,
    paths: &[PaintPath],
    fallback_color: egui::Color32,
) {
    let scale = rect.width() / 24.0;
    for path in paths {
        let points = path.points.iter().map(|p| rect.min + p.to_vec2() * scale).collect();
        let color = path.color.unwrap_or(fallback_color);
        if path.filled {
            painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
        } else {
            painter.add(egui::Shape::line(points, Stroke::new(path.width * scale, color)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_arrow_and_ui_svgs_are_valid() {
        for (_, svg) in ARROW_SVGS {
            let paths = paint_paths(svg);
            assert!(!paths.is_empty());
            for path in paths {
                assert!(path.points.len() >= 2);
                assert!(path.points.iter().all(|p| p.x >= 0.0 && p.x <= 24.0 && p.y >= 0.0 && p.y <= 24.0));
            }
        }
        for svg in UI_SVGS {
            let paths = paint_paths(svg);
            assert!(!paths.is_empty());
            for path in paths {
                assert!(path.points.len() >= 2);
                assert!(path.points.iter().all(|p| p.x >= 0.0 && p.x <= 24.0 && p.y >= 0.0 && p.y <= 24.0));
            }
        }
    }
}

#[cfg(test)]
mod paint_tests {
    use super::*;
    #[test]
    fn all_paint_svg_paths_are_valid() {
        for svg in PAINT_SVGS {
            let paths = paint_paths(svg);
            assert!(!paths.is_empty());
            for path in paths {
                assert!(path.points.len() >= 2);
                assert!(path.points.iter().all(|p| p.x >= 0.0 && p.x <= 24.0 && p.y >= 0.0 && p.y <= 24.0));
            }
        }
    }
    #[test]
    fn svg_path_tokens_split_commands_signs_and_separators() {
        assert_eq!(svg_path_tokens("M2-3.5,4h.01+1z"), ["M", "2", "-3.5", "4", "h", ".01", "+1", "z"]);
        assert_eq!(svg_path_arguments(&svg_path_tokens("1 2"), 0, 'h'), Some((1, 1.0, 0.0)));
        assert_eq!(svg_path_arguments(&svg_path_tokens("1"), 0, 'L'), None);
    }
    #[test]
    fn svg_paths_handle_relative_commands_curves_and_separate_subpaths() {
        let paths = svg_line_paths("M2 3h4v5H2z M10 12.01h.01");
        assert_eq!(paths.len(), 2);
        assert_eq!(
            paths[0],
            vec![
                Pos2::new(2.0, 3.0),
                Pos2::new(6.0, 3.0),
                Pos2::new(6.0, 8.0),
                Pos2::new(2.0, 8.0),
                Pos2::new(2.0, 3.0)
            ]
        );
        assert!((paths[1][1].x - 10.01).abs() < 0.001);
        let curve = svg_line_paths("M1 2 C3 4 5 6 7 8");
        assert_eq!(curve.len(), 1);
        assert_eq!(curve[0].first(), Some(&Pos2::new(1.0, 2.0)));
        assert_eq!(curve[0].last(), Some(&Pos2::new(7.0, 8.0)));
        let quad = svg_line_paths("M0 0 Q5 10 10 0 T20 0");
        assert_eq!(quad.len(), 1);
        assert_eq!(quad[0].last(), Some(&Pos2::new(20.0, 0.0)));
        assert!(svg_line_paths("M1 2 S3 4 5 6").is_empty());
    }
    #[test]
    fn pipette_svg_parses_all_arcs_within_bounds() {
        let paths = paint_paths(PAINT_SVGS[5]);
        assert_eq!(paths.len(), 3);
        for path in &paths {
            assert!(path.points.len() >= 2);
            assert!(path.points.iter().all(|p| p.x >= 0.0 && p.x <= 24.0 && p.y >= 0.0 && p.y <= 24.0));
        }
        assert!(paths[0].points.len() > 10);
        assert!(paths[1].points.len() > 10);
        assert_eq!(paths[2].points.first(), Some(&Pos2::new(2.0, 22.0)));
    }
}
