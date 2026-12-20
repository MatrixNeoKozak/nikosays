//! Генерирует таблицу `FACEPICS` из `src/facepics/*.png`.

use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let facepics_dir = manifest_dir.join("src/facepics");
    println!("cargo:rerun-if-changed={}", facepics_dir.display());

    let mut entries: Vec<(String, String)> = fs::read_dir(&facepics_dir)
        .expect("read src/facepics")
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("png") {
                return None;
            }
            let stem = path.file_stem()?.to_str()?.to_string();
            let file = path.file_name()?.to_str()?.to_string();
            Some((stem, file))
        })
        .collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));

    if !entries.iter().any(|(stem, _)| stem == "niko") {
        panic!("src/facepics/niko.png is required as the default facepic");
    }

    let mut out = String::new();
    out.push_str(&format!(
        "pub static FACEPICS: [(&str, &[u8]); {}] = [\n",
        entries.len()
    ));
    for (stem, file) in &entries {
        out.push_str(&format!(
            "    ({stem:?}, include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/src/facepics/{file}\"))),\n"
        ));
    }
    out.push_str("];\n");
    out.push_str(
        "pub static DEFAULT_FACEPIC: &[u8] = include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/src/facepics/niko.png\"));\n",
    );

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    write_if_changed(&out_dir.join("facepics.rs"), &out);
}

fn write_if_changed(path: &Path, contents: &str) {
    if fs::read_to_string(path).ok().as_deref() == Some(contents) {
        return;
    }
    fs::write(path, contents).expect("write facepics.rs");
}
