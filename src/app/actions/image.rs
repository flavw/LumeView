//! Whole-image commands: text placeholders and creating a new empty image.

use crate::app::App;
use eframe::egui::{self, Vec2};
use image::{Rgba, RgbaImage};
use std::sync::Arc;

impl App {
    /// Opens the text tool, placed at the selection when there is one.
    pub(crate) fn insert_text(&mut self) {
        if self.document.image.is_some() && !self.background.busy && !self.chrome.fullscreen {
            self.edits.editor.enabled = true;
            self.edits.editor.select_tool(crate::paint::Tool::Text);
        }
    }
    /// Values for the `$` placeholders of the text tool, from the open file.
    pub(crate) fn text_placeholders(&self) -> crate::text_style::Placeholders {
        let path = self.document.path.as_deref();
        let (width, height) = self.dimensions();
        let taken = path
            .and_then(|path| std::fs::File::open(path).ok())
            .and_then(|file| exif::Reader::new().read_from_container(&mut std::io::BufReader::new(file)).ok())
            .and_then(|exif| {
                exif.get_field(exif::Tag::DateTimeOriginal, exif::In::PRIMARY)
                    .map(|field| field.display_value().to_string())
            })
            .unwrap_or_default();
        crate::text_style::Placeholders {
            file: path
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            folder: path.and_then(|p| p.parent()).map(|p| p.display().to_string()).unwrap_or_default(),
            width,
            height,
            taken,
        }
    }
    /// Opens the New image dialog, using the open image's size or the last chosen defaults.
    pub(crate) fn open_new_image_dialog(&mut self) {
        let defaults = self.settings.new_image;
        let (w, h) = self
            .document
            .image
            .as_ref()
            .map(|i| i.dimensions())
            .unwrap_or((defaults.width, defaults.height));
        self.feedback.dialog = Some(crate::app::dialogs::Dialog::NewImage(
            crate::app::dialogs::NewImage::from_defaults(w, h, defaults.color, defaults.transparent),
        ));
    }
    /// Replaces the open image with an empty `w`×`h` one filled with `color`, unsaved and
    /// outside any folder.
    pub(crate) fn new_image(&mut self, ctx: &egui::Context, w: u32, h: u32, color: [u8; 4]) {
        self.loader.cancel();
        self.animation.stop();
        self.document.loading = None;
        self.document.path = None;
        self.document.file_bytes = None;
        self.document.created = None;
        self.document.book = None;
        self.document.files.clear();
        self.document.index = 0;
        self.document.jpeg = None;
        self.document.file_undo = None;
        let pixels = Arc::new(RgbaImage::from_pixel(w, h, Rgba(color)));
        self.edits.saved_image = Some(pixels.clone());
        self.document.image = Some(pixels);
        self.edits.history.clear();
        self.edits.redo.clear();
        self.edits.selection = None;
        self.edits.lossless = false;
        self.edits.dirty = true;
        self.view.pan = Vec2::ZERO;
        self.view.zoom_notice = None;
        self.feedback.center_notice = None;
        self.update_texture(ctx);
    }
}
