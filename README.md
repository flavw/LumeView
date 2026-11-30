# LumeView

A minimalist image viewer and basic editor written in Rust, inspired by IrfanView. Browse folders quickly, crop wallpapers, make simple edits and read CBZ comics.

**Opens** JPEG, PNG, WebP, JPEG XL (JXL), AVIF, GIF, SVG and more. **Saves** JPEG, PNG, WebP and JPEG XL (JXL).

![LumeView with its default interface](docs/screenshot.jpg)

## Download

LumeView is available for **64-bit Windows**. Choose one of these installation options:

- **Microsoft Store:** [Install LumeView from the Microsoft Store](https://apps.microsoft.com/detail/9n0wr4v1nxkf).
- **EXE installer:** Open the [latest GitHub release](https://github.com/flavw/LumeView/releases/latest), download **LumeView-Setup.exe**, and run it. The installer creates a Start menu shortcut and registers LumeView in **Open with**; your default apps are not changed.
- **Manual ZIP:** Open the [latest GitHub release](https://github.com/flavw/LumeView/releases/latest), download the **Windows x64 ZIP**, extract it, and run **LumeView/lumeview.exe**. Keep the `tools` folder beside the executable. No automatic installer or registry changes are performed; file associations are configured manually.

See the [manual installation instructions](docs/manual-installation.md).

## Features

- Fast folder navigation, animated GIF playback and support for common image formats, SVG and CBZ comics.
- Fullscreen viewing, slideshows, seven zoom modes and cursor-centered zoom.
- Wallpaper cropping with preset or custom aspect ratios, anchored canvas resizing, and lossless JPEG cropping and rotation.
- Basic editing in Paint dialog: brush, fill, clone stamp, spot healing, Remove, shapes, arrows and floating text, with undo/redo.
- Image effects and adjustments, including black and white, sepia, brightness, contrast and saturation.
- Batch resizing, conversion and renaming; horizontal or vertical panorama creation.
- View AI generation metadata and preserve it when saving or converting supported formats.
- Customizable shortcuts, dark/light/neon themes, and English, Portuguese, Spanish, French, German and Japanese interfaces.

![LumeView Paint dialog](docs/screenshot-paint.jpg)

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

## Build the Windows EXE installer

After building the release executable, run `powershell -File installer/build.ps1`. Place the ImageMagick and jpegtran distributions under `tools/` first. The script creates `LumeView-Setup.exe`; `/S` enables silent installation. See [installer exit codes](installer/STORE-INSTALLER.md).

## License and AI assistance

LumeView's own source code and assets are dedicated to the public domain under **CC0 1.0 Universal**. See [LICENSE](LICENSE). Third-party libraries and bundled tools retain their respective licenses; see [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) and their accompanying notices.

This project was programmed with AI assistance. AI tools were also used to create the cat icon. LumeView is an independent project and is not affiliated with IrfanView.
