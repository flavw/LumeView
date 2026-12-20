# LumeView

A minimalist image viewer and basic editor written in Rust, inspired by IrfanView. Browse folders quickly, crop wallpapers, make quick edits, read CBZ comics and inspect AI generation metadata.

![LumeView with its default interface](docs/screenshot.jpg)

## Download

Available for **64-bit Windows**:

- **Microsoft Store:** [Install from the Microsoft Store](https://apps.microsoft.com/detail/9n0wr4v1nxkf)
- **EXE installer:** Download **LumeView-Setup.exe** from the [latest release](https://github.com/flavw/LumeView/releases/latest)
- **Portable ZIP:** Download **Windows x64 ZIP** from the [latest release](https://github.com/flavw/LumeView/releases/latest), extract it, and run `LumeView/lumeview.exe` (keep the `tools` folder beside it). See [manual installation](docs/manual-installation.md).
- **Linux:** Maintained by **Kalirhan** at [github.com/darklenre/LumeView](https://github.com/darklenre/LumeView) ([releases](https://github.com/darklenre/LumeView/releases/latest)).

## Features

- **Fast viewing & navigation:** JPEG, PNG, WebP, JXL, AVIF, animated GIF/WebP/APNG, SVG and CBZ comics; fullscreen, seven zoom modes, cursor-centered zoom, lock zoom (`Shift+L`), keep scroll (`Ctrl+Shift+K`), fit window to image, folder watching, sorting, wildcard filter (`Shift+T`) and search (`Ctrl+F`) with extension and size quick filters.
- **Comparison & analysis:** side-by-side compare with synchronized zoom/scroll, diff view and PSNR/SSIM metrics; histogram (`Shift+H`), animation frame stepping (`G` + Page Up/Down) and frame extraction.
- **Cropping & selections:** wallpaper presets and custom ratios, lossless JPEG crop/rotate, rectangle/ellipse/freehand selections, guides, invert, numeric sizing, cut/cut outside, paste into/beside, strip insert/remove, auto-crop borders and grid overlay.
- **Geometry & canvas:** fine rotation, straightening and auto-deskew, skew, 4-point perspective correction, anchored canvas resize (including blurred fill), frames, rounded/shape masks, drop shadows, tiling, export tiles, resizing with resampling filters and sharpening, and new empty images (`Shift+N`).
- **Text & Paint dialog (`F12`):** text overlays (`Ctrl+T`) with placeholders and captions, watermarks, plus brush, dodge/burn, fill, clone stamp, spot healing, Remove, shapes, arrows and floating text with undo/redo.
- **Effects with live preview:** color corrections, per-channel tone curves, hue, temperature, auto-adjust, B&W, sepia, negative, threshold/adaptive threshold, channel ops, posterize, color reduction with dithering, color replacement, transparency, sharpen, blur, motion blur, median denoise, vignette, red-eye reduction, highlight overlay and artistic filters.
- **Saving & formats:** JPEG, PNG, WebP, JXL, AVIF, GIF, TIFF, BMP, ICO, TGA, PPM, JPEG 2000 and PDF; save profiles, estimated JPEG size/quality, palette editor (JASC-PAL), sidecar renaming and default `image-DD-MM-YYYY.<ext>` name for untitled images.
- **Multipage TIFF & PDF:** page navigation, reordering, rotating, removing, inserting and extracting pages. PDF, EPS, PS and AI are skipped when browsing folders.
- **JPEG & EXIF tools:** lossless folder/file ops (`Shift+J`), comments, IPTC, XMP copy, EXIF date shifting and GPS map links.
- **Batch & slideshows:** multi-threaded batch convert, resize, edit, watermark, rename, panorama creation, reusable profiles and headless CLI (`lumeview batch --help`); slideshows with transitions, text, music and export to MP4 (`ffmpeg`), HTML gallery or contact sheets.
- **Tools:** screen capture (`Ctrl+Shift+A`, Windows and Linux portal), OCR (`tesseract`) with QR/barcode decoding (`zbarimg`), print layout dialog and on-demand update check.
- **AI metadata:** inspect generation parameters and preserve them in WebP/JXL/PNG/JPEG saves and batch conversion.
- **Customization:** remappable shortcuts (`F1` lists them all), dark/light/neon themes and 15 languages (EN, PT, ES, FR, DE, IT, NL, PL, TR, RU, UK, JA, ZH-CN, ZH-TW, KO).

## Build from source

Install Rust and native build tools (`windres` or `rc.exe` on Windows):

```sh
cargo build --release --bin lumeview
cargo test --bin lumeview
cargo clippy --bin lumeview -- -D warnings
```

Native libraries handle JPEG/PNG/WebP/GIF/BMP/TIFF/ICO. Additional formats and lossless JPEG operations use **ImageMagick** and **jpegtran** on demand (bundled on Windows; otherwise on `PATH`, under `tools/`, or via `LUMEVIEW_MAGICK` / `LUMEVIEW_JPEGTRAN`).

- **Arch Linux:** run `makepkg -si` inside `packaging/arch/` (pulls in ImageMagick and libjpeg-turbo).
- **Windows installer:** place ImageMagick and jpegtran under `tools/` and run `powershell -File installer/build.ps1` to generate `LumeView-Setup.exe` (`/S` for silent install; see [exit codes](installer/STORE-INSTALLER.md)).

## Credits & license

Created by **flavw** with co-author **Kalirhan** ([github.com/darklenre](https://github.com/darklenre)).

LumeView's source and assets are public domain under **CC0 1.0 Universal** ([LICENSE](LICENSE)). Third-party libraries and bundled tools keep their own licenses ([THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt)).

Programmed with AI assistance. LumeView is independent and not affiliated with IrfanView.
