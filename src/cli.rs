//! Headless CLI batch processing (`lumeview batch ...`), reusing [`crate::batch`] and
//! [`crate::backend`] without opening the GUI window.

use crate::{
    backend::{self, Encoding, Format},
    batch::{self, Naming, Resize},
};
use std::path::{Path, PathBuf};

/// Parsed arguments for `lumeview batch`.
#[derive(Debug, PartialEq)]
pub struct BatchArgs {
    pub inputs: Vec<PathBuf>,
    pub output_dir: PathBuf,
    pub format: Format,
    pub quality: u8,
    pub grayscale: bool,
    pub resize: Option<Resize>,
    pub enlarge: bool,
    pub recursive: bool,
    pub pattern: String,
    pub replace: bool,
}

const USAGE: &str = "\
Usage: lumeview batch <input...> -o <output-dir> [options]

Options:
  -o, --output <dir>     Output directory (required)
  -f, --format <ext>     Output format: jpg, png, webp, jxl, avif, gif, bmp, tiff, ico, tga, ppm, jp2, pdf (default: jpg)
  -q, --quality <1-100>  Encoding quality (default: 80)
  --grayscale            Save in grayscale
  --width <px>           Max width (keeps aspect ratio when --height is set)
  --height <px>          Max height
  --percent <n>          Scale by percentage
  --long-side <px>       Resize so longer side matches <px>
  --short-side <px>      Resize so shorter side matches <px>
  --megapixels <n>       Resize to total megapixels
  --enlarge              Allow enlarging images smaller than the target size
  -r, --recursive        Include subfolders when an input is a directory
  --pattern <pat>        Rename pattern ($N name, # counter, $E date taken, $D today; default: $N)
  --replace              Overwrite existing output files instead of failing
";

fn parse_format(value: &str) -> Result<Format, String> {
    let ext = value.trim().trim_start_matches('.').to_ascii_lowercase();
    let normalized = match ext.as_str() {
        "jpeg" => "jpg",
        "tif" => "tiff",
        other => other,
    };
    Format::ALL
        .into_iter()
        .find(|f| f.ext() == normalized)
        .ok_or_else(|| format!("Unsupported output format: {value}"))
}

pub fn parse_batch(args: &[String]) -> Result<BatchArgs, String> {
    let mut inputs = Vec::new();
    let mut output_dir: Option<PathBuf> = None;
    let mut format = Format::Jpeg;
    let mut quality = 80u8;
    let mut grayscale = false;
    let mut width: Option<u32> = None;
    let mut height: Option<u32> = None;
    let mut resize: Option<Resize> = None;
    let mut enlarge = false;
    let mut recursive = false;
    let mut pattern = "$N".to_owned();
    let mut replace = false;

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        let next = |idx: &mut usize| -> Result<&str, String> {
            *idx += 1;
            args.get(*idx).map(String::as_str).ok_or_else(|| format!("Missing value for {arg}"))
        };
        match arg {
            "-o" | "--output" => output_dir = Some(PathBuf::from(next(&mut i)?)),
            "-f" | "--format" => format = parse_format(next(&mut i)?)?,
            "-q" | "--quality" => {
                let raw = next(&mut i)?;
                quality = raw
                    .parse::<u8>()
                    .ok()
                    .filter(|q| (1..=100).contains(q))
                    .ok_or_else(|| format!("Invalid quality (1–100): {raw}"))?;
            }
            "--grayscale" => grayscale = true,
            "--width" => {
                let raw = next(&mut i)?;
                width = Some(raw.parse::<u32>().map_err(|_| format!("Invalid width: {raw}"))?);
            }
            "--height" => {
                let raw = next(&mut i)?;
                height = Some(raw.parse::<u32>().map_err(|_| format!("Invalid height: {raw}"))?);
            }
            "--percent" => {
                let raw = next(&mut i)?;
                let v = raw.parse::<f64>().map_err(|_| format!("Invalid percent: {raw}"))?;
                resize = Some(Resize::Percent(v));
            }
            "--long-side" => {
                let raw = next(&mut i)?;
                let v = raw.parse::<u32>().map_err(|_| format!("Invalid long side: {raw}"))?;
                resize = Some(Resize::LongSide(v));
            }
            "--short-side" => {
                let raw = next(&mut i)?;
                let v = raw.parse::<u32>().map_err(|_| format!("Invalid short side: {raw}"))?;
                resize = Some(Resize::ShortSide(v));
            }
            "--megapixels" => {
                let raw = next(&mut i)?;
                let v = raw.parse::<f64>().map_err(|_| format!("Invalid megapixels: {raw}"))?;
                resize = Some(Resize::Megapixels(v));
            }
            "--enlarge" => enlarge = true,
            "-r" | "--recursive" => recursive = true,
            "--pattern" => pattern = next(&mut i)?.to_owned(),
            "--replace" => replace = true,
            "-h" | "--help" => return Err(USAGE.to_owned()),
            other if other.starts_with('-') => return Err(format!("Unknown option: {other}\n\n{USAGE}")),
            path => inputs.push(PathBuf::from(path)),
        }
        i += 1;
    }

    if resize.is_none() && (width.is_some() || height.is_some()) {
        resize = Some(match (width, height) {
            (Some(w), Some(h)) => Resize::Pixels(w, h, true),
            (Some(w), None) => Resize::Pixels(w, u32::MAX, true),
            (None, Some(h)) => Resize::Pixels(u32::MAX, h, true),
            (None, None) => unreachable!(),
        });
    }

    if inputs.is_empty() {
        return Err(format!("No input files or folders specified.\n\n{USAGE}"));
    }
    let output_dir =
        output_dir.ok_or_else(|| format!("Output directory (-o / --output) is required.\n\n{USAGE}"))?;

    Ok(BatchArgs { inputs, output_dir, format, quality, grayscale, resize, enlarge, recursive, pattern, replace })
}

fn collect_inputs(inputs: &[PathBuf], recursive: bool) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for path in inputs {
        if path.is_dir() {
            files.extend(batch::images_in(path, recursive));
        } else if path.is_file() {
            files.push(path.clone());
        }
    }
    files
}

fn run_batch(parsed: &BatchArgs) -> Result<(usize, usize), String> {
    std::fs::create_dir_all(&parsed.output_dir)
        .map_err(|e| format!("Failed to create output directory {}: {e}", parsed.output_dir.display()))?;
    let files = collect_inputs(&parsed.inputs, parsed.recursive);
    if files.is_empty() {
        return Err("No supported input images found.".to_owned());
    }
    let naming = Naming { pattern: parsed.pattern.clone(), start: 1, step: 1, replacements: Vec::new() };
    let encoding = Encoding { quality: parsed.quality, grayscale: parsed.grayscale, ..Encoding::default() };
    let (mut ok, mut failed) = (0usize, 0usize);
    for (index, source) in files.iter().enumerate() {
        let step = (|| -> backend::Result<()> {
            let loaded = backend::load(source)?;
            let output_img = match parsed.resize {
                Some(resize) => batch::resized(&loaded.pixels, resize, parsed.enlarge)?,
                None => loaded.pixels.as_ref().clone(),
            };
            let name = naming.filename(index, source, parsed.format.ext())?;
            let dest = Path::new(&parsed.output_dir).join(name);
            if !parsed.replace && dest.exists() {
                return Err(crate::error::Error::Message("Destination already exists."));
            }
            backend::export_with(&output_img, &dest, parsed.format, &encoding)
        })();
        match step {
            Ok(()) => ok += 1,
            Err(err) => {
                failed += 1;
                eprintln!("Error processing {}: {}", source.display(), err.user_message());
            }
        }
    }
    Ok((ok, failed))
}

/// Runs headless CLI commands when invoked with `batch` or `--help`/`-h`.
/// Returns `Some(exit_code)` when handled, or `None` to launch the GUI normally.
pub fn maybe_run() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("batch") => match parse_batch(&args[1..]) {
            Ok(parsed) => match run_batch(&parsed) {
                Ok((ok, failed)) => {
                    println!("Processed {ok} image(s), {failed} failed.");
                    Some(if failed == 0 { 0 } else { 1 })
                }
                Err(err) => {
                    eprintln!("{err}");
                    Some(1)
                }
            },
            Err(msg) => {
                if msg == USAGE {
                    println!("{msg}");
                    Some(0)
                } else {
                    eprintln!("{msg}");
                    Some(2)
                }
            }
        },
        Some("--help" | "-h") => {
            println!("LumeView {}\n\nOpen an image: lumeview [path]\n\n{USAGE}", env!("CARGO_PKG_VERSION"));
            Some(0)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_batch_flags() {
        let raw = [
            "in_dir",
            "-o",
            "out_dir",
            "--format",
            "webp",
            "--quality",
            "85",
            "--long-side",
            "1200",
            "--grayscale",
            "--recursive",
            "--pattern",
            "$N_###",
            "--replace",
        ]
        .map(String::from);
        let parsed = parse_batch(&raw).unwrap();
        assert_eq!(parsed.inputs, vec![PathBuf::from("in_dir")]);
        assert_eq!(parsed.output_dir, PathBuf::from("out_dir"));
        assert_eq!(parsed.format, Format::Webp);
        assert_eq!(parsed.quality, 85);
        assert_eq!(parsed.resize, Some(Resize::LongSide(1200)));
        assert!(parsed.grayscale);
        assert!(parsed.recursive);
        assert_eq!(parsed.pattern, "$N_###");
        assert!(parsed.replace);
    }

    #[test]
    fn rejects_invalid_format_or_missing_output() {
        assert!(parse_batch(&["a.png".into()]).is_err());
        assert!(parse_batch(&["a.png".into(), "-o".into(), "out".into(), "-f".into(), "xyz".into()]).is_err());
        assert!(parse_batch(&["a.png".into(), "-o".into(), "out".into(), "-q".into(), "0".into()]).is_err());
    }
}
