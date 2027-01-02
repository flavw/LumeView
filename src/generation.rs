//! Read embedded generation text without decoding pixels or invoking another process.
use std::io::Read;
const LIMIT: usize = 4 * 1024 * 1024;
fn split_zero(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let i = bytes.iter().position(|b| *b == 0)?;
    Some((&bytes[..i], &bytes[i + 1..]))
}
fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|b| char::from(*b)).collect()
}
fn inflate(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    flate2::read::ZlibDecoder::new(bytes).take((LIMIT + 1) as u64).read_to_end(&mut out).ok()?;
    (out.len() <= LIMIT).then_some(out)
}
pub fn png_text(data: &[u8]) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    if !data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return rows;
    }
    let mut at = 8usize;
    let mut total = 0;
    while let Some(header) = data.get(at..at.saturating_add(8)) {
        let len = u32::from_be_bytes(header[..4].try_into().unwrap()) as usize;
        let Some(end) = at.checked_add(12).and_then(|n| n.checked_add(len)) else {
            break;
        };
        let Some(chunk) = data.get(at + 8..end.saturating_sub(4)) else {
            break;
        };
        if end > data.len() {
            break;
        }
        let kind = &header[4..8];
        if len <= LIMIT && matches!(kind, b"tEXt" | b"zTXt" | b"iTXt") {
            if let Some((key, rest)) = split_zero(chunk) {
                let text = match kind {
                    b"tEXt" => Some(latin1(rest)),
                    b"zTXt" => rest.strip_prefix(&[0]).and_then(inflate).map(|b| latin1(&b)),
                    b"iTXt" => (|| {
                        let (&flag, rest) = rest.split_first()?;
                        let (&method, rest) = rest.split_first()?;
                        if method != 0 || flag > 1 {
                            return None;
                        }
                        let (_, rest) = split_zero(rest)?;
                        let (_, text) = split_zero(rest)?;
                        if flag == 1 {
                            inflate(text).and_then(|b| String::from_utf8(b).ok())
                        } else {
                            String::from_utf8(text.to_vec()).ok()
                        }
                    })(),
                    _ => None,
                };
                if let Some(text) = text {
                    total += text.len();
                    if total > LIMIT {
                        break;
                    }
                    rows.push((latin1(key), text));
                }
            }
        }
        at = end;
        if kind == b"IEND" {
            break;
        }
    }
    rows
}
pub fn exif_from_image(data: &[u8]) -> Option<exif::Exif> {
    if let Some(tiff) =
        crate::jxl_metadata::exif_tiff(data).filter(|tiff| tiff.len() <= 32 * 1024 * 1024 + 64)
    {
        return exif::Reader::new().read_raw(tiff.to_vec()).ok();
    }
    if let Ok(exif) = exif::Reader::new().read_from_container(&mut std::io::Cursor::new(data)) {
        return Some(exif);
    }
    if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        let mut at = 12usize;
        while let Some(header) = data.get(at..at.checked_add(8)?) {
            let len = u32::from_le_bytes(header[4..8].try_into().ok()?) as usize;
            let end = at.checked_add(8)?.checked_add(len)?;
            let chunk = data.get(at + 8..end)?;
            if &header[..4] == b"EXIF" {
                return exif::Reader::new()
                    .read_raw(chunk.strip_prefix(b"Exif\0\0").unwrap_or(chunk).to_vec())
                    .ok();
            }
            at = end.checked_add(len % 2)?;
        }
    }
    None
}
pub fn user_comment(data: &[u8]) -> String {
    if let Some(text) = data.strip_prefix(b"ASCII\0\0\0") {
        return String::from_utf8_lossy(text).trim_end_matches('\0').to_owned();
    }
    if let Some(mut text) = data.strip_prefix(b"UNICODE\0") {
        let little = text.starts_with(&[0xff, 0xfe]);
        if text.starts_with(&[0xfe, 0xff]) || little {
            text = &text[2..];
        }
        let units: Vec<u16> = text
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| if little { u16::from_le_bytes([p[0], p[1]]) } else { u16::from_be_bytes([p[0], p[1]]) })
            .collect();
        return String::from_utf16_lossy(&units).trim_end_matches('\0').to_owned();
    }
    String::from_utf8_lossy(data).trim_end_matches('\0').to_owned()
}

/// Structured summary extracted from ComfyUI or A1111/Forge generation metadata.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AiSummary {
    pub positive: Option<String>,
    pub negative: Option<String>,
    pub model: Option<String>,
    pub loras: Vec<String>,
    pub seed: Option<String>,
    pub steps: Option<String>,
    pub cfg: Option<String>,
    pub sampler: Option<String>,
    pub scheduler: Option<String>,
}

impl AiSummary {
    pub fn is_empty(&self) -> bool {
        self.positive.is_none()
            && self.negative.is_none()
            && self.model.is_none()
            && self.loras.is_empty()
            && self.seed.is_none()
            && self.steps.is_none()
            && self.cfg.is_none()
            && self.sampler.is_none()
            && self.scheduler.is_none()
    }

    /// Compact single-line summary of sampling parameters (`Steps`, `CFG`, `Sampler`, `Scheduler`, `Seed`).
    pub fn params_line(&self) -> Option<String> {
        let mut parts = Vec::new();
        if let Some(steps) = &self.steps {
            parts.push(format!("Steps: {steps}"));
        }
        if let Some(cfg) = &self.cfg {
            parts.push(format!("CFG: {cfg}"));
        }
        if let Some(sampler) = &self.sampler {
            parts.push(format!("Sampler: {sampler}"));
        }
        if let Some(scheduler) = &self.scheduler {
            parts.push(format!("Scheduler: {scheduler}"));
        }
        if let Some(seed) = &self.seed {
            parts.push(format!("Seed: {seed}"));
        }
        (!parts.is_empty()).then(|| parts.join(" · "))
    }
}

/// Extracts `(positive, negative)` prompts from a ComfyUI `prompt` JSON graph.
#[cfg(test)]
pub fn comfyui_prompts(prompt_json: &str) -> Option<(Option<String>, Option<String>)> {
    let summary = comfyui_summary(prompt_json)?;
    (summary.positive.is_some() || summary.negative.is_some())
        .then_some((summary.positive, summary.negative))
}

/// Extracts prompts, model, LoRAs and sampling parameters from a ComfyUI `prompt` JSON graph.
pub fn comfyui_summary(prompt_json: &str) -> Option<AiSummary> {
    use serde_json::Value;
    use std::collections::HashSet;

    let root = serde_json::from_str::<Value>(prompt_json).ok()?;
    let nodes = root.as_object()?;

    fn link_id(v: &Value) -> Option<&str> {
        v.as_array()?.first()?.as_str()
    }

    fn link_ref(v: &Value) -> Option<(&str, Option<u64>)> {
        let arr = v.as_array()?;
        let id = arr.first()?.as_str()?;
        let slot = arr.get(1).and_then(Value::as_u64);
        Some((id, slot))
    }

    /// Reads text captured by a display node (such as `ShowText|pysssss`) linked to the same
    /// `(node_id, output_slot)` when the source node itself does not embed its emitted text.
    fn resolve_observer_text(
        nodes: &serde_json::Map<String, Value>,
        target_id: &str,
        target_slot: Option<u64>,
    ) -> Option<String> {
        let mut ids: Vec<&str> = nodes.keys().map(String::as_str).collect();
        ids.sort_unstable();
        for observer_id in ids {
            if observer_id == target_id {
                continue;
            }
            let Some(node) = nodes.get(observer_id) else { continue };
            let Some(inputs) = node.get("inputs").and_then(Value::as_object) else { continue };
            let matches_link = ["text", "string", "value", "source"]
                .iter()
                .any(|key| inputs.get(*key).and_then(link_ref) == Some((target_id, target_slot)));
            if !matches_link {
                continue;
            }
            let class_type = node.get("class_type").and_then(Value::as_str).unwrap_or("");
            let is_display = class_type.contains("ShowText")
                || class_type.contains("DisplayText")
                || class_type.contains("PreviewText")
                || inputs.contains_key("text_0");
            if !is_display {
                continue;
            }
            let mut parts: Vec<(usize, &str)> = inputs
                .iter()
                .filter_map(|(k, v)| {
                    let idx = k.strip_prefix("text_")?.parse::<usize>().ok()?;
                    let s = v.as_str()?.trim();
                    (!s.is_empty()).then_some((idx, s))
                })
                .collect();
            if !parts.is_empty() {
                parts.sort_by_key(|(idx, _)| *idx);
                return Some(parts.into_iter().map(|(_, s)| s).collect::<Vec<_>>().join("\n"));
            }
        }
        None
    }

    fn resolve_scalar<'a>(
        nodes: &'a serde_json::Map<String, Value>,
        val: &'a Value,
        visited: &mut HashSet<&'a str>,
    ) -> Option<String> {
        match val {
            Value::String(s) => {
                let t = s.trim();
                (!t.is_empty()).then(|| t.to_owned())
            }
            Value::Number(n) => Some(n.to_string()),
            Value::Array(_) => {
                let id = link_id(val)?;
                if !visited.insert(id) {
                    return None;
                }
                let res = nodes.get(id)?.get("inputs")?.as_object().and_then(|inputs| {
                    for key in ["value", "seed", "noise_seed", "int", "float", "string", "text"] {
                        if let Some(v) = inputs.get(key) {
                            if let Some(found) = resolve_scalar(nodes, v, visited) {
                                return Some(found);
                            }
                        }
                    }
                    None
                });
                visited.remove(id);
                res
            }
            _ => None,
        }
    }

    fn resolve_bool<'a>(
        nodes: &'a serde_json::Map<String, Value>,
        val: &'a Value,
        visited: &mut HashSet<&'a str>,
    ) -> Option<bool> {
        if let Some(b) = val.as_bool() {
            return Some(b);
        }
        let id = val.as_array()?.first()?.as_str()?;
        if !visited.insert(id) {
            return None;
        }
        let inputs = nodes.get(id)?.get("inputs")?.as_object()?;
        let result = inputs
            .get("value")
            .or_else(|| inputs.get("boolean"))
            .and_then(|v| resolve_bool(nodes, v, visited));
        visited.remove(id);
        result
    }

    fn resolve_text<'a>(
        nodes: &'a serde_json::Map<String, Value>,
        val: &'a Value,
        visited: &mut HashSet<&'a str>,
    ) -> Option<String> {
        if let Some(s) = val.as_str() {
            let trimmed = s.trim();
            return (!trimmed.is_empty()).then(|| trimmed.to_owned());
        }
        let (id, slot) = link_ref(val)?;
        if !visited.insert(id) {
            return None;
        }
        let result = (|| {
            let node = nodes.get(id)?;
            let class_type = node.get("class_type").and_then(Value::as_str).unwrap_or("");
            let inputs = node.get("inputs")?.as_object()?;

            if class_type.contains("Concat") {
                let delim = inputs.get("delimiter").and_then(Value::as_str).unwrap_or("");
                let a = inputs.get("string_a").and_then(|v| resolve_text(nodes, v, visited));
                let b = inputs.get("string_b").and_then(|v| resolve_text(nodes, v, visited));
                return match (a, b) {
                    (Some(a), Some(b)) => Some(format!("{a}{delim}{b}")),
                    (Some(a), None) => Some(a),
                    (None, Some(b)) => Some(b),
                    (None, None) => None,
                };
            }

            if class_type.contains("Switch") {
                if let Some(sw) =
                    inputs.get("switch").and_then(|v| resolve_bool(nodes, v, &mut HashSet::new()))
                {
                    let branch = if sw { "on_true" } else { "on_false" };
                    if let Some(v) = inputs.get(branch) {
                        return resolve_text(nodes, v, visited);
                    }
                }
            }

            for key in ["string", "source", "text", "value", "prompt", "text_0"] {
                if let Some(v) = inputs.get(key) {
                    if let Some(found) = resolve_text(nodes, v, visited) {
                        return Some(found);
                    }
                }
            }
            None
        })()
        .or_else(|| resolve_observer_text(nodes, id, slot));
        visited.remove(id);
        result
    }

    fn resolve_conditioning<'a>(
        nodes: &'a serde_json::Map<String, Value>,
        val: &'a Value,
        visited: &mut HashSet<&'a str>,
    ) -> Option<String> {
        let id = val.as_array()?.first()?.as_str()?;
        if !visited.insert(id) {
            return None;
        }
        let result = (|| {
            let node = nodes.get(id)?;
            let class_type = node.get("class_type").and_then(Value::as_str).unwrap_or("");
            if class_type == "ConditioningZeroOut" {
                return None;
            }
            let inputs = node.get("inputs")?.as_object()?;

            for key in ["text", "text_g", "text_l", "prompt", "string"] {
                if let Some(v) = inputs.get(key) {
                    if let Some(found) = resolve_text(nodes, v, &mut HashSet::new()) {
                        return Some(found);
                    }
                }
            }

            if class_type.contains("Switch") {
                if let Some(sw) =
                    inputs.get("switch").and_then(|v| resolve_bool(nodes, v, &mut HashSet::new()))
                {
                    let branch = if sw { "on_true" } else { "on_false" };
                    if let Some(v) = inputs.get(branch) {
                        return resolve_conditioning(nodes, v, visited);
                    }
                }
            }

            for key in ["conditioning", "conditioning_1", "positive"] {
                if let Some(v) = inputs.get(key) {
                    if let Some(found) = resolve_conditioning(nodes, v, visited) {
                        return Some(found);
                    }
                }
            }
            None
        })();
        visited.remove(id);
        result
    }

    let mut summary = AiSummary::default();

    let mut candidates: Vec<(u8, &str, &serde_json::Map<String, Value>)> = Vec::new();
    for (id, node) in nodes {
        let Some(inputs) = node.get("inputs").and_then(Value::as_object) else {
            continue;
        };
        let has_pos_neg = inputs.get("positive").and_then(link_id).is_some()
            || inputs.get("negative").and_then(link_id).is_some();
        if !has_pos_neg {
            continue;
        }
        let class_type = node.get("class_type").and_then(Value::as_str).unwrap_or("");
        let priority = if class_type.contains("Sampler") {
            0
        } else if class_type.contains("Guider") {
            1
        } else {
            2
        };
        candidates.push((priority, id.as_str(), inputs));
    }
    candidates.sort_by_key(|(priority, id, _)| (*priority, *id));

    for (_, _, inputs) in &candidates {
        let positive = inputs
            .get("positive")
            .and_then(|v| resolve_conditioning(nodes, v, &mut HashSet::new()));
        let negative = inputs
            .get("negative")
            .and_then(|v| resolve_conditioning(nodes, v, &mut HashSet::new()));
        if positive.is_some() || negative.is_some() {
            summary.positive = positive;
            summary.negative = negative;
            summary.steps = inputs.get("steps").and_then(|v| resolve_scalar(nodes, v, &mut HashSet::new()));
            summary.cfg = inputs.get("cfg").and_then(|v| resolve_scalar(nodes, v, &mut HashSet::new()));
            summary.seed = inputs
                .get("seed")
                .or_else(|| inputs.get("noise_seed"))
                .and_then(|v| resolve_scalar(nodes, v, &mut HashSet::new()));
            summary.sampler =
                inputs.get("sampler_name").and_then(|v| resolve_scalar(nodes, v, &mut HashSet::new()));
            summary.scheduler =
                inputs.get("scheduler").and_then(|v| resolve_scalar(nodes, v, &mut HashSet::new()));
            break;
        }
    }

    // Fallback: inspect CLIPTextEncode nodes titled Positive / Negative directly.
    if summary.positive.is_none() && summary.negative.is_none() {
        for (id, node) in nodes {
            let class_type = node.get("class_type").and_then(Value::as_str).unwrap_or("");
            if !class_type.contains("CLIPTextEncode") {
                continue;
            }
            let title = node
                .get("_meta")
                .and_then(|m| m.get("title"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_ascii_lowercase();
            let text = node
                .get("inputs")
                .and_then(|i| i.get("text"))
                .and_then(|v| resolve_text(nodes, v, &mut HashSet::from([id.as_str()])));
            if title.contains("negative") && summary.negative.is_none() {
                summary.negative = text;
            } else if summary.positive.is_none() {
                summary.positive = text;
            }
        }
    }

    // Extract model (checkpoint / UNET) and active LoRAs deterministically by node id.
    let mut sorted_ids: Vec<&str> = nodes.keys().map(String::as_str).collect();
    sorted_ids.sort_unstable();
    for id in sorted_ids {
        let Some(node) = nodes.get(id) else { continue };
        let Some(inputs) = node.get("inputs").and_then(Value::as_object) else { continue };
        let class_type = node.get("class_type").and_then(Value::as_str).unwrap_or("");

        if summary.model.is_none() {
            for key in ["ckpt_name", "unet_name", "model_name"] {
                if key == "model_name"
                    && (class_type.contains("SAM") || class_type.contains("Ultralytics") || class_type.contains("Detector"))
                {
                    continue;
                }
                if let Some(name) = inputs.get(key).and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
                    summary.model = Some(name.trim().to_owned());
                    break;
                }
            }
        }

        if let Some(lora_name) = inputs.get("lora_name").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
            let strength = inputs
                .get("strength_model")
                .or_else(|| inputs.get("strength"))
                .and_then(|v| resolve_scalar(nodes, v, &mut HashSet::new()));
            let entry = match strength {
                Some(s) => format!("{} ({s})", lora_name.trim()),
                None => lora_name.trim().to_owned(),
            };
            if !summary.loras.contains(&entry) {
                summary.loras.push(entry);
            }
        }

        // Power Lora Loader (rgthree): lora_1, lora_2, ... objects with {on: true, lora, strength}.
        for (k, v) in inputs {
            if k.starts_with("lora_") {
                if let Some(obj) = v.as_object() {
                    if obj.get("on").and_then(Value::as_bool) == Some(true) {
                        if let Some(name) = obj.get("lora").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
                            let entry = match obj.get("strength").and_then(|s| s.as_f64()) {
                                Some(s) => format!("{} ({s})", name.trim()),
                                None => name.trim().to_owned(),
                            };
                            if !summary.loras.contains(&entry) {
                                summary.loras.push(entry);
                            }
                        }
                    }
                }
            }
        }
    }

    (!summary.is_empty()).then_some(summary)
}

/// Parses Automatic1111 / Forge `parameters` text into a structured [`AiSummary`].
pub fn a1111_summary(text: &str) -> Option<AiSummary> {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.starts_with('{') {
        return None;
    }
    let has_neg = trimmed.contains("Negative prompt:");
    let has_steps = trimmed.contains("Steps:");
    if !has_neg && !has_steps {
        return None;
    }

    let mut summary = AiSummary::default();
    let (before_steps, params_part) = if let Some(idx) = trimmed.rfind("\nSteps:") {
        (&trimmed[..idx], Some(&trimmed[idx + 1..]))
    } else if trimmed.starts_with("Steps:") {
        ("", Some(trimmed))
    } else {
        (trimmed, None)
    };

    if let Some(idx) = before_steps.find("Negative prompt:") {
        let pos = before_steps[..idx].trim();
        let neg = before_steps[idx + "Negative prompt:".len()..].trim();
        if !pos.is_empty() {
            summary.positive = Some(pos.to_owned());
        }
        if !neg.is_empty() {
            summary.negative = Some(neg.to_owned());
        }
    } else if !before_steps.trim().is_empty() {
        summary.positive = Some(before_steps.trim().to_owned());
    }

    if let Some(params) = params_part {
        for field in params.split(", ") {
            let Some((k, v)) = field.split_once(':') else { continue };
            let (k, v) = (k.trim(), v.trim());
            if v.is_empty() {
                continue;
            }
            match k {
                "Steps" => summary.steps = Some(v.to_owned()),
                "CFG scale" => summary.cfg = Some(v.to_owned()),
                "Sampler" => summary.sampler = Some(v.to_owned()),
                "Schedule type" => summary.scheduler = Some(v.to_owned()),
                "Seed" => summary.seed = Some(v.to_owned()),
                "Model" => summary.model = Some(v.to_owned()),
                _ => {}
            }
        }
    }

    (!summary.is_empty()).then_some(summary)
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    fn png(chunks: Vec<(&[u8], Vec<u8>)>) -> Vec<u8> {
        let mut data = b"\x89PNG\r\n\x1a\n".to_vec();
        for (kind, body) in chunks {
            data.extend((body.len() as u32).to_be_bytes());
            data.extend(kind);
            data.extend(body);
            data.extend([0; 4]);
        }
        data
    }
    #[test]
    fn real_png_jpeg_webp_generation_metadata_is_read() {
        let pixels = image::RgbaImage::new(16, 16);
        for name in ["generation.png", "generation.jpg", "generation.webp"] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name);
            let rows = crate::image_details::information(Some(&path), &pixels).unwrap();
            assert!(
                rows.iter().any(|(_, v)| v.contains("gatinho café 日本")
                    && v.contains("Seed: 42")
                    && v.contains("Negative prompt: blur")),
                "missing prompt in {name}: {rows:?}"
            );
        }
    }
    #[test]
    fn png_text_variants_preserve_prompt_and_json() {
        let prompt = "cat\nNegative prompt: blur\nSteps: 20, Seed: 42";
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(prompt.as_bytes()).unwrap();
        let compressed = z.finish().unwrap();
        let data = png(vec![
            (b"tEXt", [b"parameters\0".as_slice(), prompt.as_bytes()].concat()),
            (b"zTXt", [b"parameters\0\0".as_slice(), &compressed].concat()),
            (
                b"iTXt",
                [b"workflow\0\0\0\0\0".as_slice(), "{\"prompt\":\"gatinho café\"}".as_bytes()].concat(),
            ),
        ]);
        let rows = png_text(&data);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].1, prompt);
        assert_eq!(rows[1].1, prompt);
        assert!(rows[2].1.contains("café"));
        assert!(png_text(&data[..12]).is_empty());
    }
    #[test]
    fn exif_unicode_comment_is_decoded() {
        let text = "gatinho 日本\nSeed: 42";
        let mut bytes = b"UNICODE\0".to_vec();
        for unit in text.encode_utf16() {
            bytes.extend(unit.to_be_bytes());
        }
        assert_eq!(user_comment(&bytes), text);
        assert_eq!(user_comment(b"ASCII\0\0\0cat"), "cat");
    }
    #[test]
    fn comfyui_prompts_extract_positive_and_negative() {
        let synthetic = r#"{
            "1": {"class_type": "CLIPTextEncode", "inputs": {"text": "sunny forest"}},
            "2": {"class_type": "CLIPTextEncode", "inputs": {"text": "blurry, lowres"}},
            "3": {"class_type": "KSampler", "inputs": {"positive": ["1", 0], "negative": ["2", 0]}}
        }"#;
        assert_eq!(
            comfyui_prompts(synthetic),
            Some((Some("sunny forest".into()), Some("blurry, lowres".into())))
        );

        let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
        let p1 = examples.join("ComfyUI_00014_.png");
        if let Ok(bytes) = std::fs::read(&p1) {
            let prompt = png_text(&bytes).into_iter().find(|(k, _)| k == "prompt").unwrap().1;
            let summary = comfyui_summary(&prompt).unwrap();
            assert_eq!(
                summary.positive.as_deref(),
                Some("1girl, beautiful young woman, summer dress, floral dress, forest, lush greenery, sunlight through trees, dappled light, standing among flowers, gentle smile, long hair, detailed eyes, soft breeze, nature scenery, vibrant colors, realistic lighting, highly detailed, masterpiece, best quality, outdoors, enchanting atmosphere")
            );
            assert_eq!(
                summary.negative.as_deref(),
                Some("bad quality, worst quality, worst detail, sketch, bad hands, sweat, bad anatomy, deformed, artist name, watermark, signature, patreon, twitter username")
            );
            assert_eq!(summary.model.as_deref(), Some("WAI-Nsfw-Illustrious-17.safetensors"));
            assert_eq!(summary.steps.as_deref(), Some("32"));
            assert_eq!(summary.sampler.as_deref(), Some("euler_ancestral"));
            assert!(!summary.loras.is_empty());
        }
        let p2 = examples.join("Krea2_turbo_00006_.png");
        if let Ok(bytes) = std::fs::read(&p2) {
            let prompt = png_text(&bytes).into_iter().find(|(k, _)| k == "prompt").unwrap().1;
            let summary = comfyui_summary(&prompt).unwrap();
            assert!(summary.positive.as_deref().unwrap_or("").contains("snowy winter scene"));
            assert_eq!(summary.negative, None);
            assert_eq!(summary.model.as_deref(), Some("DaSiWa-Krea2-Turbo-UC-CuteDisaster-v2.safetensors"));
            assert_eq!(summary.steps.as_deref(), Some("8"));
            assert!(!summary.loras.is_empty());
        }

        let a1111 = a1111_summary(
            "cat in forest\nNegative prompt: blurry, bad hands\nSteps: 28, Sampler: Euler a, CFG scale: 7, Seed: 42, Model: dreamshaper",
        )
        .unwrap();
        assert_eq!(a1111.positive.as_deref(), Some("cat in forest"));
        assert_eq!(a1111.negative.as_deref(), Some("blurry, bad hands"));
        assert_eq!(a1111.steps.as_deref(), Some("28"));
        assert_eq!(a1111.model.as_deref(), Some("dreamshaper"));
    }

    #[test]
    fn comfyui_prompts_recover_extracted_text_from_show_text_observer() {
        let workflow = r#"{
            "3": {"class_type": "easy wildcards", "inputs": {"text": "fallback positive"}},
            "4": {"class_type": "easy wildcards", "inputs": {"text": "bad quality, worst quality"}},
            "36": {"class_type": "CLIPTextEncode", "inputs": {"text": ["39", 0]}},
            "38": {"class_type": "CLIPTextEncode", "inputs": {"text": ["4", 1]}},
            "39": {"class_type": "RegexReplace", "inputs": {"string": ["47", 2]}},
            "47": {
                "class_type": "LoadImageWithPrompts",
                "inputs": {"image": "source.png", "use_image_metadata": true, "fallback_positive": ["3", 1]}
            },
            "49": {
                "class_type": "UltimateSDUpscale",
                "inputs": {"positive": ["61", 0], "negative": ["61", 1], "steps": 18, "cfg": 6.0}
            },
            "61": {"class_type": "ControlNetApplyAdvanced", "inputs": {"positive": ["36", 0], "negative": ["38", 0]}},
            "78": {
                "class_type": "ShowText|pysssss",
                "inputs": {"text_0": "masterpiece, best quality, absurdres, winter xmas", "text": ["47", 2]},
                "_meta": {"title": "Extracted Positive"}
            },
            "79": {
                "class_type": "ShowText|pysssss",
                "inputs": {"text_0": "wrong slot text", "text": ["47", 3]}
            }
        }"#;
        let summary = comfyui_summary(workflow).unwrap();
        assert_eq!(
            summary.positive.as_deref(),
            Some("masterpiece, best quality, absurdres, winter xmas")
        );
        assert_eq!(summary.negative.as_deref(), Some("bad quality, worst quality"));
        assert_eq!(summary.steps.as_deref(), Some("18"));
    }
}
