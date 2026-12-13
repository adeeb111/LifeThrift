//! The parser sidecar (lt-parse) is bundled with the app, and tauri-build stops the build when it is missing. Tests and
//! debug builds don't need it, so for them an empty stand-in is made, with a warning; the app then says the parser is
//! missing when a file is read. A release build without the real sidecar stops, as before, and says how to build it.
fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    let ext = if target.contains("windows") { ".exe" } else { "" };
    let path = std::path::PathBuf::from(format!("binaries/lt-parse-{target}{ext}"));
    println!("cargo:rerun-if-changed={}", path.display());
    let real = std::fs::metadata(&path).map(|m| m.len() > 0).unwrap_or(false);
    if !real {
        let how = "cargo build --release -p lt-parsers --bin lt-parse, then copy target/release/lt-parse to";
        if std::env::var("PROFILE").as_deref() == Ok("release") {
            panic!("The parser sidecar is missing. Build it first: {how} desktop/src-tauri/{}", path.display());
        }
        let _ = std::fs::create_dir_all("binaries");
        if !path.exists() {
            let _ = std::fs::write(&path, b"");
        }
        println!("cargo:warning=No parser sidecar yet: an empty stand-in is used, so this build can't read files. {how} desktop/src-tauri/{}", path.display());
    }
    tauri_build::build()
}