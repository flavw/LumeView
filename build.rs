use std::{collections::BTreeMap, env, fmt::Write as _, path::PathBuf, process::Command};

const LANGUAGES: [&str; 14] =
    ["pt", "es", "fr", "de", "it", "ja", "zh", "ru", "ko", "pl", "tr", "uk", "nl", "zh-TW"];

fn generate_i18n_table(out: &PathBuf) {
    println!("cargo:rerun-if-changed=src/i18n/translations.json");
    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let json_path = manifest_dir.join("src/i18n/translations.json");
    let raw = std::fs::read_to_string(&json_path).expect("read src/i18n/translations.json");
    let map: BTreeMap<String, BTreeMap<String, String>> =
        serde_json::from_str(&raw).expect("parse src/i18n/translations.json");

    let mut code = String::with_capacity(raw.len() + 4096);
    code.push_str("const TABLE: &[(&str, [&str; 14])] = &[\n");
    for (source, entry) in &map {
        let _ = write!(code, "    ({source:?}, [");
        for (i, lang) in LANGUAGES.iter().enumerate() {
            if i > 0 {
                code.push_str(", ");
            }
            let text = entry.get(*lang).map(String::as_str).unwrap_or("");
            let _ = write!(code, "{text:?}");
        }
        code.push_str("]),\n");
    }
    code.push_str("];\n");
    std::fs::write(out.join("i18n_table.rs"), code).expect("write i18n_table.rs");
}

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    generate_i18n_table(&out);

    println!("cargo:rerun-if-changed=assets/lumeview.ico");
    println!("cargo:rerun-if-changed=assets/lumeview-cbz.ico");
    println!("cargo:rerun-if-changed=assets/lumeview-image.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let icon = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("assets/lumeview.ico");
    let comic_icon =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("assets/lumeview-cbz.ico");
    let image_icon =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("assets/lumeview-image.ico");
    let rc = out.join("lumeview.rc");
    std::fs::write(
        &rc,
        format!(
            "1 ICON \"{}\"\n2 ICON \"{}\"\n3 ICON \"{}\"\n",
            icon.display().to_string().replace('\\', "/"),
            comic_icon.display().to_string().replace('\\', "/"),
            image_icon.display().to_string().replace('\\', "/")
        ),
    )
    .unwrap();
    let gnu = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu");
    let obj = out.join(if gnu { "icon.o" } else { "icon.res" });
    let status = if gnu {
        Command::new("windres").arg(&rc).arg(&obj).status()
    } else {
        Command::new("rc.exe").arg("/nologo").arg(format!("/fo{}", obj.display())).arg(&rc).status()
    }
    .expect("Windows resource compiler required");
    assert!(status.success());
    println!("cargo:rustc-link-arg={}", obj.display());
}
