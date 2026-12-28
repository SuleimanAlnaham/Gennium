//! The catalog of extensions that were tried in Gennium. It is one file, signed as a whole, so that no server has to be
//! asked while somebody searches; see docs/extension-store.md. `tools/shop.py` makes it from the entries in `extensions/`.
//!
//! One catalog comes with Gennium. A newer one is looked for once a day, in a release of its own on GitHub.
use crate::crx::{signed, unb64, whole};
use crate::web::{http_max, sha256};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

/// The public half of the key that signs catalogs. Like the one for new versions of Gennium, it is not on GitHub.
const KEY: &str = match option_env!("GENNIUM_UJI_KATALOG") {
    Some(k) => k, // only for test builds
    None => "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEu11D/EFnUbArDZZ/NUTS+0TsOR1G7q5BQqV0Do6MkFtOBSg1U30ZecWxGU4fxmvtX95psetdaHx5yWZBfpua2Q==",
};
const OWN: (&[u8], &str) = (include_bytes!("../assets/shop/catalog.json"), include_str!("../assets/shop/catalog.sig"));
const FILES: (&str, &str) = ("toko.json", "toko.sig");
/// Name of the release, and the most a catalog may weigh.
const RELEASE: &str = "extensions/";
const MAX: usize = 4_000_000;

/// The system this Gennium is for, as the catalog calls it.
const HERE: &str = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "macos" } else { "linux" };

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Works {
    Yes,
    Part,
    No,
    Untried,
}

#[derive(Deserialize, Default)]
pub struct Tried {
    pub version: String,
    pub date: String,
    /// Of its package, as Google names it too.
    sha256: String,
}

/// An extension that turned out to be harmful.
#[derive(Deserialize)]
pub struct Bad {
    id: String,
    why: Texts,
    /// Address of the report.
    source: String,
}

impl Bad {
    pub fn why(&self) -> String {
        format!("{}\n{}", told(&self.why), self.source)
    }
}

/// The present day as the catalog writes it.
pub fn today() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
}

type Texts = HashMap<String, String>;

#[derive(Deserialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub by: String,
    about: Texts,
    /// What it is for, where Gennium itself asks for such extensions: `passwords`.
    #[serde(default)]
    pub kind: String,
    /// Address of its source code, or of its maker.
    pub source: String,
    works: HashMap<String, String>,
    #[serde(default)]
    note: Texts,
    pub tried: Tried,
    /// The permissions of the version that was tried, as its manifest names them.
    pub may: Vec<String>,
}

/// The text in the language of Gennium, or in English.
fn told(t: &Texts) -> &str {
    let code = crate::lang::code();
    let short = code.split('-').next().unwrap_or("en");
    [code, short, "en"].iter().find_map(|l| t.get(*l)).map_or("", |s| s)
}

impl Entry {
    pub fn about(&self) -> &str {
        told(&self.about)
    }
    /// What does not work, when it works in part.
    pub fn note(&self) -> &str {
        told(&self.note)
    }
    pub fn works(&self) -> Works {
        match self.works.get(HERE).map(String::as_str) {
            Some("yes") => Works::Yes,
            Some("part") => Works::Part,
            Some("no") => Works::No,
            _ => Works::Untried,
        }
    }
    /// Every one of the words, in lower case, is somewhere in its name, its maker, or its description.
    fn fits(&self, words: &[String]) -> bool {
        let all = [self.name.as_str(), &self.by, self.about(), self.about.get("en").map_or("", |s| s), &self.id].join("\n").to_lowercase();
        words.iter().all(|w| all.contains(w.as_str()))
    }
}

#[derive(Deserialize)]
pub struct Catalog {
    /// Only grows. Whoever sends an older catalog again cannot bring back what a newer one has corrected.
    number: u64,
    pub made: String,
    /// After this day it is known to be old: somebody may be keeping newer ones away.
    until: String,
    pub list: Vec<Entry>,
    /// Gennium switches these off, wherever they came from, and does not install them.
    #[serde(default)]
    bad: Vec<Bad>,
}

/// The number in the signature file, when the rest of it is a good signature of the catalog `raw` under that number.
fn sealed(key: &str, raw: &[u8], seal: &str) -> Option<u64> {
    let (number, sig) = seal.trim().split_once(' ')?;
    let sum: String = sha256(raw).iter().map(|b| format!("{b:02x}")).collect();
    signed(&unb64(key)?, &unb64(sig)?, &whole(format!("Gennium catalog {number} {sum}").into_bytes()), true).then(|| number.parse().ok())?
}

fn read(key: &str, raw: &[u8], seal: &str) -> Option<Catalog> {
    let number = sealed(key, raw, seal)?;
    serde_json::from_slice::<Catalog>(raw).ok().filter(|c| c.number == number)
}

/// The newest catalog there is: the one from GitHub, or the one that came with Gennium.
pub fn open(dir: &Path) -> Catalog {
    let kept = || read(KEY, &std::fs::read(dir.join(FILES.0)).ok()?, &std::fs::read_to_string(dir.join(FILES.1)).ok()?);
    let own = read(KEY, OWN.0, OWN.1).unwrap_or_else(|| Catalog { number: 0, made: String::new(), until: String::new(), list: Vec::new(), bad: Vec::new() });
    kept().filter(|k| k.number > own.number).unwrap_or(own)
}

/// Look for a newer catalog. True when there is one now.
pub fn refresh(dir: &Path) -> bool {
    let Some((_, files)) = crate::update::source() else { return false };
    let have = open(dir).number;
    fetch(KEY, &format!("{files}{RELEASE}"), have, &today()).is_some_and(|(raw, seal)| {
        // The signature last: until it is there, the pair does not fit, and the catalog that came with Gennium counts.
        std::fs::write(dir.join(FILES.0), raw).is_ok() && std::fs::write(dir.join(FILES.1), seal).is_ok()
    })
}

/// A catalog with a higher number than `have` that is still good `today`, and its signature. The signature file is small and
/// says the number, so that is all that is asked for on most days.
fn fetch(key: &str, base: &str, have: u64, today: &str) -> Option<(Vec<u8>, String)> {
    let seal = String::from_utf8(http_max("GET", &format!("{base}catalog.sig"), "", &[], 1000).ok()?).ok()?;
    let number: u64 = seal.split(' ').next()?.parse().ok()?;
    if number <= have {
        return None;
    }
    let raw = http_max("GET", &format!("{base}catalog-{number}.json"), "", &[], MAX).ok()?;
    let new = read(key, &raw, &seal)?;
    (!new.old(today)).then_some((raw, seal))
}

impl Catalog {
    pub fn bad(&self, id: &str) -> Option<&Bad> {
        self.bad.iter().find(|b| b.id == id)
    }
    /// The package with this SHA-256 is the one that was tried.
    pub fn tried(&self, id: &str, sum: &str) -> bool {
        !sum.is_empty() && self.list.iter().any(|e| e.id == id && e.tried.sha256 == sum)
    }
    pub fn old(&self, today: &str) -> bool {
        self.until.as_str() < today
    }
    /// The entries these words describe, in the order of the catalog. All of them without any words.
    pub fn find(&self, text: &str) -> Vec<usize> {
        // A pasted address stands for the extension it leads to.
        let words = match crate::crx::meant(text) {
            Some(id) => vec![id],
            None => text.to_lowercase().split_whitespace().map(String::from).collect(),
        };
        (0..self.list.len()).filter(|i| self.list[*i].fits(&words)).collect()
    }
}

#[cfg(test)]
#[path = "shop_test.rs"]
mod tests;
