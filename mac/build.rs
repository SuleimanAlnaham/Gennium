//! The scripts that run on web pages are the same on every system. They live in `src/engine.rs`, which itself only
//! builds on Windows, so the ones used here are taken out of it, to be kept in one place.
use std::path::PathBuf;

const WANTED: [&str; 7] = ["DARK_JS", "READABLE_JS", "STILL_JS", "READER_JS", "ADCLEAN", "WALL_JS", "STOREFIX"];

fn main() {
    let from = "../src/engine.rs";
    println!("cargo:rerun-if-changed={from}");
    println!("cargo:rerun-if-changed=build.rs");
    let text = std::fs::read_to_string(from).expect(from).replace("\r\n", "\n");
    let mut out = String::new();
    for name in WANTED {
        let head = format!("const {name}: &str = r#\"");
        let at = text.find(&head).unwrap_or_else(|| panic!("{name} is no longer in {from}"));
        let end = at + text[at..].find("\"#;").expect("end of the script") + 3;
        out += &format!("pub {}\n", &text[at..end]);
    }
    std::fs::write(PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("pages.rs"), out).unwrap();
}
