//! Lossless removal of AI generation metadata from PNG, WebP, JPEG and JPEG XL containers.
//! Pixel data is copied byte-for-byte without re-encoding.

use crate::{
    error::{Error, Result},
    publish,
};
use std::path::{Path, PathBuf};

const PNG_SIG: &[u8] = b"\x89PNG\r\n\x1a\n";
const JXL_SIG: &[u8] = b"\0\0\0\x0cJXL \x0d\x0a\x87\x0a";

/// Removes AI metadata chunks/segments from `data` without re-encoding pixels.
/// Returns the rewritten container bytes and whether any metadata was removed.
pub fn strip_bytes(data: &[u8]) -> Result<(Vec<u8>, bool)> {
    if data.starts_with(PNG_SIG) {
        strip_png(data)
    } else if data.get(..4) == Some(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        strip_webp(data)
    } else if data.starts_with(&[0xff, 0xd8]) {
        strip_jpeg(data)
    } else if data.starts_with(JXL_SIG) {
        strip_jxl(data)
    } else {
        Err(Error::Message("AI metadata removal is not supported for this file format."))
    }
}

/// Strips AI metadata from `path` in place using an atomic staged replacement.
/// Returns `Ok(true)` when metadata was removed, `Ok(false)` when none was present.
pub fn strip_file(path: &Path) -> Result<bool> {
    let data = std::fs::read(path)?;
    let (cleaned, changed) = strip_bytes(&data)?;
    if !changed {
        return Ok(false);
    }
    let dir = path.parent().unwrap_or(Path::new("."));
    let suffix = path.extension().and_then(|e| e.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
    let mut staged = publish::stage_in(dir, &suffix)?;
    std::io::Write::write_all(&mut staged, &cleaned)?;
    staged.as_file().sync_all()?;
    publish::publish(staged, path, publish::Collision::Replace)?;
    Ok(true)
}

/// Strips AI metadata from `path` into a new `{stem}_clean.{ext}` copy beside the original,
/// leaving the original untouched. Returns `Ok(Some(dest))` when created, `Ok(None)` when no
/// AI metadata was found.
pub fn strip_to_copy(path: &Path) -> Result<Option<PathBuf>> {
    let data = std::fs::read(path)?;
    let (cleaned, changed) = strip_bytes(&data)?;
    if !changed {
        return Ok(None);
    }
    let dir = path.parent().unwrap_or(Path::new("."));
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let ext = path.extension().unwrap_or_default().to_string_lossy();
    let suffix = if ext.is_empty() { String::new() } else { format!(".{ext}") };
    let mut staged = publish::stage_in(dir, &suffix)?;
    std::io::Write::write_all(&mut staged, &cleaned)?;
    let dest = publish::publish_numbered(staged, dir, &stem, "clean", &ext)?;
    Ok(Some(dest))
}

fn is_ai_png_keyword(keyword: &[u8]) -> bool {
    let lower = keyword.to_ascii_lowercase();
    matches!(
        lower.as_slice(),
        b"parameters"
            | b"prompt"
            | b"workflow"
            | b"comfyui"
            | b"comment"
            | b"description"
            | b"negative_prompt"
            | b"generation_data"
    )
}

fn strip_png(data: &[u8]) -> Result<(Vec<u8>, bool)> {
    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(PNG_SIG);
    let mut at = PNG_SIG.len();
    let mut changed = false;
    while at < data.len() {
        let header = data.get(at..at + 8).ok_or_else(|| Error::Other("Truncated PNG chunk.".into()))?;
        let len = u32::from_be_bytes(header[..4].try_into().unwrap()) as usize;
        let end = at
            .checked_add(12)
            .and_then(|n| n.checked_add(len))
            .ok_or_else(|| Error::Other("Invalid PNG chunk.".into()))?;
        let full = data.get(at..end).ok_or_else(|| Error::Other("Truncated PNG chunk.".into()))?;
        let kind = &header[4..8];
        let payload = &full[8..8 + len];
        let drop = matches!(kind, b"tEXt" | b"zTXt" | b"iTXt")
            && payload.iter().position(|&b| b == 0).is_some_and(|nul| is_ai_png_keyword(&payload[..nul]));
        if drop {
            changed = true;
        } else {
            out.extend_from_slice(full);
        }
        at = end;
        if kind == b"IEND" {
            break;
        }
    }
    Ok((out, changed))
}

fn write_webp_chunk(out: &mut Vec<u8>, kind: &[u8], body: &[u8]) {
    out.extend_from_slice(kind);
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(body);
    if body.len() % 2 == 1 {
        out.push(0);
    }
}

fn strip_webp(data: &[u8]) -> Result<(Vec<u8>, bool)> {
    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(b"RIFF\0\0\0\0WEBP");
    let mut at = 12usize;
    let mut changed = false;
    while at < data.len() {
        let header = data.get(at..at + 8).ok_or(Error::Message("Truncated WebP chunk"))?;
        let kind = &header[..4];
        let size = u32::from_le_bytes(header[4..8].try_into().unwrap()) as usize;
        let end = at.checked_add(8 + size).ok_or(Error::Message("Invalid WebP size"))?;
        let body = data.get(at + 8..end).ok_or(Error::Message("Truncated WebP data"))?;
        if kind == b"EXIF" || kind == b"XMP " {
            changed = true;
        } else if kind == b"VP8X" && body.len() == 10 {
            let mut extended = body.to_vec();
            let cleared = extended[0] & !(8 | 4);
            if cleared != extended[0] {
                extended[0] = cleared;
            }
            write_webp_chunk(&mut out, kind, &extended);
        } else {
            write_webp_chunk(&mut out, kind, body);
        }
        at = end + size % 2;
    }
    let riff_size = u32::try_from(out.len() - 8).map_err(|_| Error::Message("WebP too large"))?;
    out[4..8].copy_from_slice(&riff_size.to_le_bytes());
    Ok((out, changed))
}

fn strip_jpeg(data: &[u8]) -> Result<(Vec<u8>, bool)> {
    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(&data[..2]);
    let mut at = 2usize;
    let mut changed = false;
    while at < data.len() {
        if data[at] != 0xff {
            return Err(Error::Message("This is not a valid JPEG file."));
        }
        while at < data.len() && data[at] == 0xff {
            at += 1;
        }
        let marker = *data.get(at).ok_or(Error::Message("This is not a valid JPEG file."))?;
        at += 1;
        // Copy Start of Scan and everything after it untouched.
        if marker == 0xda {
            out.extend_from_slice(&[0xff, marker]);
            out.extend_from_slice(&data[at..]);
            break;
        }
        if marker == 0xd9 {
            out.extend_from_slice(&[0xff, marker]);
            break;
        }
        if marker == 0x01 || (0xd0..=0xd7).contains(&marker) {
            out.extend_from_slice(&[0xff, marker]);
            continue;
        }
        let len_bytes = data.get(at..at + 2).ok_or(Error::Message("This is not a valid JPEG file."))?;
        let seg_len = u16::from_be_bytes([len_bytes[0], len_bytes[1]]) as usize;
        if seg_len < 2 {
            return Err(Error::Message("This is not a valid JPEG file."));
        }
        let end = at.checked_add(seg_len).ok_or(Error::Message("This is not a valid JPEG file."))?;
        let seg = data.get(at..end).ok_or(Error::Message("This is not a valid JPEG file."))?;
        if marker == 0xe1 || marker == 0xfe {
            changed = true;
        } else {
            out.extend_from_slice(&[0xff, marker]);
            out.extend_from_slice(seg);
        }
        at = end;
    }
    Ok((out, changed))
}

fn take_jxl_box<'a>(remaining: &mut &'a [u8]) -> Option<(&'a [u8], &'a [u8], &'a [u8])> {
    let data = *remaining;
    let kind = data.get(4..8)?;
    let size = u32::from_be_bytes(data.get(..4)?.try_into().ok()?);
    let (length, header_size) = match size {
        0 => (data.len(), 8),
        1 => {
            let extended = u64::from_be_bytes(data.get(8..16)?.try_into().ok()?);
            (usize::try_from(extended).ok()?, 16)
        }
        size => (size as usize, 8),
    };
    let bytes = data.get(..length)?;
    let payload = bytes.get(header_size..)?;
    *remaining = data.get(length..)?;
    Some((kind, payload, bytes))
}

fn strip_jxl(data: &[u8]) -> Result<(Vec<u8>, bool)> {
    let mut remaining = data.strip_prefix(JXL_SIG).ok_or(Error::Message("Invalid JPEG XL signature"))?;
    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(JXL_SIG);
    let mut changed = false;
    while !remaining.is_empty() {
        let (kind, payload, bytes) =
            take_jxl_box(&mut remaining).ok_or(Error::Message("Invalid JPEG XL box"))?;
        let is_meta = kind == b"Exif"
            || kind == b"xml "
            || (kind == b"brob" && (payload.starts_with(b"Exif") || payload.starts_with(b"xml ")));
        if is_meta {
            changed = true;
        } else {
            out.extend_from_slice(bytes);
        }
    }
    Ok((out, changed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_png_ai_chunks_without_changing_pixels() {
        let path = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/generation.png"));
        let original = std::fs::read(path).unwrap();
        assert!(!crate::generation::png_text(&original).is_empty());
        let (cleaned, changed) = strip_bytes(&original).unwrap();
        assert!(changed);
        assert!(crate::generation::png_text(&cleaned).is_empty());
        assert_eq!(
            image::load_from_memory(&cleaned).unwrap().to_rgba8(),
            image::load_from_memory(&original).unwrap().to_rgba8()
        );
        let (_, changed_again) = strip_bytes(&cleaned).unwrap();
        assert!(!changed_again);
    }

    #[test]
    fn strips_webp_exif_without_changing_pixels() {
        let path = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/generation.webp"));
        let original = std::fs::read(path).unwrap();
        assert!(crate::generation::exif_from_image(&original).is_some());
        let (cleaned, changed) = strip_bytes(&original).unwrap();
        assert!(changed);
        assert!(crate::generation::exif_from_image(&cleaned).is_none());
        assert_eq!(
            image::load_from_memory(&cleaned).unwrap().to_rgba8(),
            image::load_from_memory(&original).unwrap().to_rgba8()
        );
    }

    #[test]
    fn strips_jpeg_exif_and_comment_without_reencoding() {
        let image = image::RgbImage::from_pixel(8, 8, image::Rgb([20, 100, 200]));
        let mut cursor = std::io::Cursor::new(Vec::new());
        image.write_to(&mut cursor, image::ImageFormat::Jpeg).unwrap();
        let with_comment = crate::jpeg_meta::set_comment(&cursor.into_inner(), "prompt test").unwrap();
        let with_exif = crate::jpeg_meta::set_exif(&with_comment, b"II*\x00\x08\x00\x00\x00\x00\x00\x00\x00\x00\x00").unwrap();
        assert!(crate::jpeg_meta::comment(&with_exif).is_some());
        assert!(crate::jpeg_meta::exif(&with_exif).is_some());

        let (cleaned, changed) = strip_bytes(&with_exif).unwrap();
        assert!(changed);
        assert!(crate::jpeg_meta::comment(&cleaned).is_none());
        assert!(crate::jpeg_meta::exif(&cleaned).is_none());
        assert_eq!(
            image::load_from_memory(&cleaned).unwrap().to_rgba8(),
            image::load_from_memory(&with_exif).unwrap().to_rgba8()
        );
    }

    #[test]
    fn strips_png_to_clean_copy_and_preserves_original() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("art.png");
        let fixture = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/generation.png"));
        let original = std::fs::read(fixture).unwrap();
        std::fs::write(&source, &original).unwrap();

        let copy = strip_to_copy(&source).unwrap().unwrap();
        assert_eq!(copy, dir.path().join("art_clean.png"));
        assert_eq!(std::fs::read(&source).unwrap(), original);
        assert!(crate::generation::png_text(&std::fs::read(&copy).unwrap()).is_empty());
        assert_eq!(strip_to_copy(&copy).unwrap(), None);
    }

    #[test]
    fn strips_jxl_exif_box_losslessly() {
        let codestream = b"\xff\x0a\x01\x02\x03\x04";
        let with_exif = crate::jxl_metadata::attach(codestream, b"II*\x00\x08\x00\x00\x00").unwrap();
        assert!(crate::jxl_metadata::exif_tiff(&with_exif).is_some());
        let (cleaned, changed) = strip_bytes(&with_exif).unwrap();
        assert!(changed);
        assert!(crate::jxl_metadata::exif_tiff(&cleaned).is_none());
        assert!(cleaned.ends_with(codestream));
    }
}
