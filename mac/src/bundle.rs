//! Extensions that come with the application, as the packages of the Chrome Web Store in `Contents/Resources/ekstensi`.
//! Every profile gets them once. After that they are like any other: the user can switch them off or remove them, and
//! new versions come from the store.
use crate::{crx, store};
use objc2_foundation::NSBundle;
use std::path::{Path, PathBuf};

/// Names of the packages this profile has already been given.
const SEEN: &str = "bawaan.json";

fn packages() -> Vec<PathBuf> {
    let dir = NSBundle::mainBundle().resourcePath().map(|p| PathBuf::from(p.to_string()).join("ekstensi"));
    let mut v: Vec<PathBuf> = dir.into_iter().flat_map(std::fs::read_dir).flatten().flatten().map(|f| f.path()).collect();
    v.retain(|p| p.extension().is_some_and(|e| e == "crx"));
    v.sort();
    v
}

/// Prepare the packages that are new for this profile, and return the ids of their extensions.
pub fn unpack(dir: &Path) -> Vec<String> {
    give(dir, packages())
}

fn give(dir: &Path, packages: Vec<PathBuf>) -> Vec<String> {
    let mut seen: Vec<String> = store::load(dir, SEEN).unwrap_or_default();
    let before = seen.len();
    let mut out = Vec::new();
    for p in packages {
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if seen.contains(&name) {
            continue;
        }
        // Not marked as given when this fails, so it is tried again next time.
        let Ok((id, _)) = crx::open_file(dir, &p) else { continue };
        if crx::folder(dir, &id).exists() {
            crx::discard(dir, &id); // the user already has it
        } else if crx::swap(dir, &id).is_ok() {
            // Not news to the user; see `sync_exts`.
            let _ = std::fs::write(crx::folder(dir, &id).with_extension("ada"), "");
            out.push(id);
        } else {
            continue;
        }
        seen.push(name);
    }
    if seen.len() != before {
        store::save(dir, SEEN, &seen);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// uBlock Origin Lite as it is shipped: given once, and not again after the user has removed it.
    #[test]
    fn ublock_sekali_saja() {
        let dir = std::env::temp_dir().join(format!("gennium-bawaan-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let all = || vec![PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/ekstensi/ublock-origin-lite.crx"))];
        let ids = give(&dir, all());
        assert_eq!(ids, ["ddkjiahejlhfcafbddmgiahcphecmpfh"]);
        let info = crx::read(&crx::folder(&dir, &ids[0])).unwrap();
        assert!(info.name.starts_with("uBlock Origin Lite") && !info.popup.is_empty(), "{}", info.name);
        assert!(give(&dir, all()).is_empty());
        std::fs::remove_dir_all(crx::folder(&dir, &ids[0])).unwrap();
        assert!(give(&dir, all()).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The real package passes, and no longer does once anything in it is changed.
    #[test]
    fn tanda_tangan() {
        let dir = std::env::temp_dir().join(format!("gennium-tanda-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (raw, file) = (std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/ekstensi/ublock-origin-lite.crx")).unwrap(), dir.join("uji.crx"));
        let good = |b: &[u8]| {
            std::fs::write(&file, b).unwrap();
            let r = crx::open_file(&dir, &file).map(|r| r.0);
            crx::discard(&dir, "ddkjiahejlhfcafbddmgiahcphecmpfh");
            r.is_ok()
        };
        assert!(good(&raw));
        let head = 12 + u32::from_le_bytes(raw[8..12].try_into().unwrap()) as usize;
        // In a signature, in the middle of the archive, in its last byte, and something added at the end.
        for at in [head / 2, head + (raw.len() - head) / 2, raw.len() - 1] {
            let mut b = raw.clone();
            b[at] ^= 1;
            assert!(!good(&b), "{at}");
        }
        assert!(!good(&[&raw[..], b"x"].concat()));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
