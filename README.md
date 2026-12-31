# LumeView

A fast, minimalist image viewer and lightweight editor written in Rust, inspired by IrfanView. Browse folders instantly, crop wallpapers, make quick retouches, read CBZ comics, and inspect or clean AI generation metadata.

![LumeView interface](docs/screenshot.webp)

## Download

**64-bit Windows**

- **Microsoft Store:** [Install from the Microsoft Store](https://apps.microsoft.com/detail/9n0wr4v1nxkf)
- **Installer (EXE):** **LumeView-Setup.exe** from the [latest release](https://github.com/flavw/LumeView/releases/latest) *(silent install: `/S`, close running instance: `--close-running`)*
- **Portable (ZIP):** **LumeView-Windows-x64.zip** from the [latest release](https://github.com/flavw/LumeView/releases/latest) — extract and run `LumeView/lumeview.exe` (keep `tools/` beside it). See [manual installation](docs/manual-installation.md).

**Linux**

- Maintained by **Kalirhan** at [github.com/darklenre/LumeView](https://github.com/darklenre/LumeView) ([releases](https://github.com/darklenre/LumeView/releases/latest)).

---

## Highlights

### Viewing & Navigation
- **Wide format support:** JPEG, PNG, WebP, JXL, AVIF, animated GIF/WebP/APNG, SVG, and CBZ comic archives.
- **Fast browsing:** prefetch cache, held-key navigation throttle, fullscreen mode, 7 zoom modes, cursor-centered zoom, lock zoom (`Shift+L`), keep scroll (`Ctrl+Shift+K`), fit window to image, and optional folder watching.
- **Organizing & search:** natural sorting, wildcard filter (`Shift+T`), `Find in folder` (`Ctrl+F`) with extension and size quick filters, wrong-extension rename prompt, and folder/CBZ boundary navigation dialog.
- **Inspection & comparison:** side-by-side compare with synced zoom/scroll, diff view, PSNR/SSIM metrics, histogram (`Shift+H`), animation frame stepping (`G` + Page Up/Down), and frame extraction.

### Editing, Cropping & Paint
- **Lossless JPEG crop by default:** rectangular selections on unedited JPEGs default to lossless `_crop` copies (configurable in **Preferences → Viewing**), with a centered save confirmation notice.
- **Selections & cropping:** wallpaper presets, custom aspect ratios, rectangle/ellipse/freehand selections, guides, invert, cut/cut outside, paste into/beside, strip insert/remove, auto-crop borders, and grid overlay.
- **Paint dialog (`F12`):** brush, **restore eraser (`E`)** to erase unsaved edits back to the original image, dodge/burn, paint bucket, clone stamp, spot healing, Remove, shapes, arrows, floating text (`Ctrl+T`), and eyedropper (`I`) with a split color sampling ring and pipette cursor.
- **Geometry & canvas:** fine rotation, straighten, auto-deskew, skew, 4-point perspective, anchored canvas resize, frames, **shape masks with soft feathered transparent edges**, drop shadows, tiling, resizing with resampling filters, and new blank images (`Shift+N`).
- **Effects with live preview:** color corrections, per-channel tone curves, hue, temperature, auto levels, B&W, sepia, negative, threshold/adaptive threshold, channel swaps (`RGB → BGR`, etc.), posterize, color reduction with dithering, color replacement, transparency, sharpen, blur, motion blur, median denoise, vignette, red-eye reduction, highlight overlay, and artistic filters.

### Metadata, Batch & Tools
- **AI generation metadata:** inspect prompts from PNG/WebP/JXL/JPEG, preserve them when saving, or strip them losslessly (creates a `_clean` copy by default; `Shift+click` modifies the original).
- **JPEG & EXIF tools:** lossless transforms (`Shift+J`), comments, IPTC, XMP copy, EXIF date shifting, and GPS map links.
- **Batch & slideshows:** multi-threaded batch conversion (resize, edits, watermark, rename, lossless AI strip, reusable profiles, and headless CLI via `lumeview batch --help`); slideshows with transitions, text, music, MP4 export (`ffmpeg`), HTML galleries, and contact sheets.
- **Extras:** multipage TIFF/PDF page editing, screen capture (`Ctrl+Shift+A`), OCR (`tesseract`), QR/barcode decoding (`zbarimg`), print layout dialog, and on-demand update check.

### Customization
- **Themes & icons:** Dark, Light, and Neon themes with independent accent colors, automatic text contrast, **Restore default theme colors**, and lightweight embedded Lucide SVG icons.
- **Shortcuts & languages:** remappable shortcuts (`F1` lists all), **Help → Reset to defaults**, and 15 languages (EN, PT, ES, FR, DE, IT, NL, PL, TR, RU, UK, JA, ZH-CN, ZH-TW, KO).

---

## Build from Source

Requires Rust and native build tools (`windres` or `rc.exe` on Windows):

```sh
cargo build --release --bin lumeview
cargo test --bin lumeview
cargo clippy --bin lumeview -- -D warnings
```

- Native crates decode/encode JPEG, PNG, WebP, GIF, BMP, TIFF, and ICO. Extra formats and lossless JPEG transforms use **ImageMagick** and **jpegtran** on demand (bundled on Windows; otherwise found in `tools/`, `PATH`, or via `LUMEVIEW_MAGICK` / `LUMEVIEW_JPEGTRAN`).
- **Arch Linux:** run `makepkg -si` inside `packaging/arch/`.
- **Windows installer:** place ImageMagick and jpegtran under `tools/` and run `powershell -File installer/build.ps1` to generate `LumeView-Setup.exe` (`/S` for silent install; see [exit codes](installer/STORE-INSTALLER.md)).

> PDF, EPS, PS, and AI files are intentionally skipped when browsing folders; PDF export and multipage editing remain supported.

## Credits & License

Created by **flavw** with co-author **Kalirhan** ([github.com/darklenre](https://github.com/darklenre)).

LumeView's source code and original assets are dedicated to the public domain under **CC0 1.0 Universal** ([LICENSE](LICENSE)). Third-party libraries, bundled tools, and embedded Lucide icons retain their respective licenses ([THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt)).

*Programmed with AI assistance. LumeView is independent and not affiliated with IrfanView.*
