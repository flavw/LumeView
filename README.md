# LumeView

A minimalist image viewer and basic editor written in Rust, inspired by IrfanView. Browse folders quickly, crop wallpapers, make simple edits and read CBZ comics.

**Opens** JPEG, PNG, WebP, JPEG XL (JXL), AVIF, GIF, SVG and more. **Saves** JPEG, PNG, WebP and JPEG XL (JXL).

![LumeView with its default interface](docs/screenshot.jpg)

## Download

### Windows (64-bit)

- **Microsoft Store:** [Download LumeView](https://apps.microsoft.com/)
- **EXE Installer:** [Download LumeView-Setup.exe](https://github.com/flavw/LumeView/releases/latest)
- **Manual ZIP:** Download the Windows x64 ZIP package, extract it, and run `LumeView/lumeview.exe`.
  - Keep the `tools` folder alongside the executable.
  - No installation or registry changes are required.
  - File associations must be configured manually.

### Arch Linux (64-bit)

- **Linux Version by darklenre:** [Download from GitHub Releases](https://github.com/darklenre/LumeView/releases)

### Manual Installation

For additional details, see the [Manual Installation Guide](docs/manual-installation.md).

## Features

- Fast folder navigation, animated GIF playback and support for common image formats, SVG and CBZ comics.
- Fullscreen viewing, slideshows, seven zoom modes and cursor-centered zoom.
- Wallpaper cropping with preset or custom aspect ratios, anchored canvas resizing, and lossless JPEG cropping and rotation.
- Basic editing in Paint dialog: brush, fill, clone stamp, spot healing, Remove, shapes, arrows and floating text, with undo/redo.
- Image effects and adjustments, including black and white, sepia, brightness, contrast and saturation.
- Batch resizing, conversion and renaming; horizontal or vertical panorama creation.
- View AI generation metadata and preserve it when saving or converting supported formats.
- Customizable shortcuts, dark/light/neon themes, and English, Portuguese, Spanish, French, German and Japanese interfaces.

See **Help → Shortcuts** for the keyboard shortcuts.

## Build from source

Install Rust and your platform's native build tools, then run:

```sh
cargo build --release --bin lumeview
```

The Windows build also needs a resource compiler (`windres` for the GNU toolchain). The shipped Windows release is tested; Linux support is present in the source but has not yet been validated as a release.

JPEG/PNG/WebP viewing uses native libraries. Additional formats such as AVIF and batch conversion use ImageMagick on demand; lossless JPEG operations use jpegtran. These tools are bundled with the Windows installer. For a source build, install them on PATH, place them under `tools/`, or set `LUMEVIEW_MAGICK` and `LUMEVIEW_JPEGTRAN` to their executable paths. They are not required for native-format navigation.

```sh
cargo test --bin lumeview
cargo clippy --bin lumeview -- -D warnings
```

## License and AI assistance

LumeView's own source code and assets are dedicated to the public domain under **CC0 1.0 Universal**. See [LICENSE](LICENSE). Third-party libraries and bundled tools retain their respective licenses; see [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) and their accompanying notices.

This project was programmed with AI assistance. AI tools were also used to create the cat icon. LumeView is an independent project and is not affiliated with IrfanView.
