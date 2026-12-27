//! The ad blocker package holds rules for Chromium extensions (`ads.json`) and styles that hide leftovers (`hide.css`).
//! WebKit has its own format for both, a content rule list, which works in private windows as well. This turns one into
//! the other. The list is compiled once per package; see `engine::use_blocker`.
use crate::blocker;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::OnceLock;

/// Everything a page can load besides documents.
const PARTS: [&str; 11] = ["image", "style-sheet", "script", "font", "svg-document", "media", "popup", "ping", "fetch", "websocket", "other"];

/// A pattern such as `||ads.com^*/banner` as a regular expression, in the small dialect of WebKit.
fn pattern(f: &str) -> Option<String> {
    if !f.is_ascii() || f.contains(char::is_control) {
        return None;
    }
    let (mut out, rest) = match (f.strip_prefix("||"), f.strip_prefix('|')) {
        (Some(r), _) => (String::from("^[^:]+://+([^:/]+\\.)?"), r),
        (_, Some(r)) => (String::from("^"), r),
        _ => (String::new(), f),
    };
    let (rest, end) = rest.strip_suffix('|').map_or((rest, false), |r| (r, true));
    let n = rest.len();
    for (i, c) in rest.char_indices() {
        match c {
            '*' => out.push_str(".*"),
            // A separator, or the end of the address.
            '^' if i + 1 == n && !end => out.push_str("([^a-zA-Z0-9_.%-].*)?$"),
            '^' => out.push_str("[^a-zA-Z0-9_.%-]"),
            '.' | '+' | '?' | '$' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    if end {
        out.push('$');
    }
    (!out.is_empty()).then_some(out)
}

fn domain(d: &str) -> String {
    format!("^[^:]+://+([^:/]+\\.)?{}[:/]", d.replace('.', "\\."))
}

/// WebKit's names for Chromium's kinds of requests. Documents are told apart by `load-context`.
fn kinds(names: &Value) -> (Vec<&'static str>, bool) {
    let (mut out, mut frames) = (Vec::new(), false);
    for n in names.as_array().into_iter().flatten().filter_map(|n| n.as_str()) {
        out.push(match n {
            "image" => "image",
            "script" => "script",
            "stylesheet" => "style-sheet",
            "font" => "font",
            "xmlhttprequest" => "fetch",
            "ping" => "ping",
            "media" => "media",
            "websocket" => "websocket",
            "other" | "object" => "other",
            "sub_frame" => {
                frames = true;
                continue;
            }
            _ => continue,
        });
    }
    out.dedup();
    (out, frames)
}

fn sites(list: &Value) -> Vec<String> {
    list.as_array().into_iter().flatten().filter_map(|d| d.as_str()).filter(|d| d.is_ascii()).map(|d| format!("*{}", d.to_ascii_lowercase())).collect()
}

/// The WebKit rules for one Chromium rule.
fn turn(rule: &Value, out: &mut impl FnMut(Value)) {
    let (c, what) = (&rule["condition"], rule["action"]["type"].as_str().unwrap_or(""));
    let action = match what {
        "block" => json!({ "type": "block" }),
        "allow" | "allowAllRequests" => json!({ "type": "ignore-previous-rules" }),
        _ => return,
    };
    let hosts = c["requestDomains"].as_array();
    let filters: Vec<String> = match (hosts, c["urlFilter"].as_str(), c["regexFilter"].as_str()) {
        (Some(l), None, None) => l.iter().filter_map(|d| d.as_str()).filter(|d| d.is_ascii()).map(domain).collect(),
        (None, Some(f), None) => pattern(f).into_iter().collect(),
        // Counted repeats and classes such as `\w` do not exist in WebKit. There are only a few dozen of these.
        (None, None, Some(_)) => return,
        (None, None, None) => vec![".*".into()],
        _ => return,
    };
    let mut base = serde_json::Map::new();
    if what == "allowAllRequests" {
        // Everything on a page with this address.
        for f in filters {
            out(json!({ "trigger": { "url-filter": ".*", "if-top-url": [f] }, "action": action }));
        }
        return;
    }
    match c["domainType"].as_str() {
        Some("thirdParty") => _ = base.insert("load-type".into(), json!(["third-party"])),
        Some("firstParty") => _ = base.insert("load-type".into(), json!(["first-party"])),
        _ => {}
    }
    let (on, off) = (sites(&c["initiatorDomains"]), sites(&c["excludedInitiatorDomains"]));
    if !on.is_empty() {
        base.insert("if-domain".into(), json!(on));
    } else if !off.is_empty() {
        base.insert("unless-domain".into(), json!(off));
    }
    let named = !c["resourceTypes"].is_null();
    let (list, frames) = if named {
        kinds(&c["resourceTypes"])
    } else {
        let (skip, no_frames) = kinds(&c["excludedResourceTypes"]);
        (PARTS.into_iter().filter(|p| !skip.contains(p)).collect(), !no_frames)
    };
    // An ad host is never a page of its own here, so "from another site" says it all, with one rule instead of two.
    let short = hosts.is_some() && !named && c["excludedResourceTypes"].is_null() && what == "block";
    for f in filters {
        let mut push = |extra: &[(&str, Value)]| {
            let mut t = base.clone();
            t.insert("url-filter".into(), f.clone().into());
            extra.iter().for_each(|(k, v)| _ = t.insert((*k).into(), v.clone()));
            out(json!({ "trigger": t, "action": action }));
        };
        if short {
            push(&[("load-type", json!(["third-party"]))]);
            continue;
        }
        if !list.is_empty() {
            push(&[("resource-type", json!(list))]);
        }
        if frames {
            push(&[("resource-type", json!(["document"])), ("load-context", json!(["child-frame"]))]);
        }
    }
}

/// Sites where the general styles do harm.
fn spared(home: &Path) -> Vec<String> {
    let m: Value = std::fs::read(home.join("manifest.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let all = m["content_scripts"][0]["exclude_matches"].as_array().into_iter().flatten();
    all.filter_map(|m| m.as_str()?.strip_prefix("*://*.")?.strip_suffix("/*").map(String::from)).collect()
}

/// The selectors that hide empty ad frames: a single class or id (nearly all of them), and the others.
///
/// WebKit builds an index of all style rules for every document. With 13,000 of them that took 4 MB in every page, and
/// again in every frame on it. So the plain names stay here, once, and pages ask about the names they really have; see
/// `HIDE_JS` in `engine.rs`.
fn selectors(home: &Path) -> (Vec<String>, Vec<String>) {
    let css = std::fs::read_to_string(home.join("hide.css")).unwrap_or_default();
    let all = css.lines().filter_map(|l| l.strip_suffix("{display:none!important}")).filter(|s| !s.is_empty()).map(String::from);
    all.partition(|s| s.len() > 1 && s.starts_with(['.', '#']) && s[1..].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
}

/// The plain names, sorted, and the sites that are spared.
struct Names(String, Vec<String>);

impl Names {
    fn read(home: &Path) -> Self {
        let mut l = selectors(home).0;
        l.sort_unstable();
        Self(l.join("\n"), spared(home))
    }
    fn hide(&self, names: &str, hosts: &[&str]) -> Option<String> {
        if hosts.iter().any(|h| blocker::parents(h).any(|h| self.1.iter().any(|n| n == h))) {
            return None;
        }
        Some(names.lines().filter(|n| blocker::line(&self.0, n).is_some()).collect::<Vec<_>>().join(","))
    }
}

/// What to hide among `names`, one `.class` or `#id` per line, on a page of `hosts`: a list of selectors. None: this
/// site is spared, and need not ask again.
pub fn hide(names: &str, hosts: &[&str]) -> Option<String> {
    static KNOWN: OnceLock<Names> = OnceLock::new();
    KNOWN.get_or_init(|| blocker::home().map_or(Names(String::new(), Vec::new()), |h| Names::read(h))).hide(names, hosts)
}

/// The selectors that are not plain names, except on the sites where they do harm.
///
/// Rules without any condition are the ones WebKit reads once per process and shares between all pages in it. So the
/// exceptions come last, as one rule that undoes the others, which is why these rules need a list of their own.
fn hiding(home: &Path, out: &mut impl FnMut(Value)) {
    // One selector WebKit does not know spoils its whole group, so the groups are small.
    for part in selectors(home).1.chunks(10) {
        out(json!({ "trigger": { "url-filter": ".*" }, "action": { "type": "css-display-none", "selector": part.join(",") } }));
    }
    let not: Vec<String> = spared(home).iter().map(|d| format!("*{d}")).collect();
    if !not.is_empty() {
        out(json!({ "trigger": { "url-filter": ".*", "if-domain": not }, "action": { "type": "ignore-previous-rules" } }));
    }
}

/// Written out one by one: all of them together would take hundreds of megabytes as values.
fn list(size: usize, fill: impl FnOnce(&mut dyn FnMut(Value))) -> String {
    let mut out = String::with_capacity(size);
    fill(&mut |v: Value| {
        out.push(if out.is_empty() { '[' } else { ',' });
        out.push_str(&v.to_string());
    });
    out.push(']');
    out
}

/// The lists made from one package: what is not loaded, and what is not shown.
pub const LISTS: [&str; 2] = ["blokir", "sembunyi"];

/// One of `LISTS` in WebKit's format. The first one takes a second or two.
pub fn convert(home: &Path, which: &str) -> Option<String> {
    if which == LISTS[1] {
        return Some(list(1 << 16, |mut out| hiding(home, &mut out)));
    }
    let mut rules: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(home.join("ads.json")).ok()?).ok()?;
    // Chromium goes by priority. WebKit goes by order, where "ignore previous rules" undoes what came before.
    rules.sort_by_key(|r| r["priority"].as_i64().unwrap_or(1));
    Some(list(16 << 20, |mut out| rules.iter().for_each(|r| turn(r, &mut out))))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn pola_alamat() {
        assert_eq!(pattern("||ads.com^").unwrap(), "^[^:]+://+([^:/]+\\.)?ads\\.com([^a-zA-Z0-9_.%-].*)?$");
        assert_eq!(pattern("/banner?id=*&x").unwrap(), "/banner\\?id=.*&x");
        assert_eq!(pattern("|https://a.b/|").unwrap(), "^https://a\\.b/$");
        assert!(pattern("iklan–x").is_none());
    }

    #[test]
    fn aturan() {
        let one = |s: &str| {
            let mut v: Vec<Value> = vec![];
            turn(&serde_json::from_str(s).unwrap(), &mut |x| v.push(x));
            v
        };
        let v = one(r#"{"action":{"type":"block"},"condition":{"requestDomains":["a.com","b.net"]}}"#);
        assert_eq!((v.len(), &v[1]["trigger"]["load-type"][0]), (2, &json!("third-party")));
        let v = one(r#"{"action":{"type":"allow"},"condition":{"urlFilter":"/x.js","resourceTypes":["script"],"initiatorDomains":["Situs.id"]}}"#);
        assert_eq!(v, [json!({"trigger":{"url-filter":"/x\\.js","resource-type":["script"],"if-domain":["*situs.id"]},"action":{"type":"ignore-previous-rules"}})]);
        let v = one(r#"{"action":{"type":"block"},"condition":{"urlFilter":"/iklan/"}}"#);
        assert_eq!((v.len(), &v[1]["trigger"]["load-context"][0]), (2, &json!("child-frame")));
    }

    /// The package that is really shipped, unpacked where the caller says.
    pub fn shipped(dir: &Path, which: &str) -> String {
        crate::blocker::prepare(dir).unwrap();
        // Not `blocker::home`: that is the folder of whichever test came first.
        convert(&dir.join("pemblokir"), which).unwrap()
    }

    #[test]
    fn paket_asli() {
        let dir = std::env::temp_dir().join(format!("gennium-aturan-{}", std::process::id()));
        let all: Vec<Value> = serde_json::from_str(&shipped(&dir, LISTS[0])).unwrap();
        // WebKit refuses lists of more than 150,000 rules.
        assert!(all.len() > 100_000 && all.len() < 150_000, "{}", all.len());
        let rest: Vec<Value> = serde_json::from_str(&shipped(&dir, LISTS[1])).unwrap();
        let (last, rest) = rest.split_last().unwrap();
        // Only rules without a condition are shared by all pages of a process.
        assert!(rest.len() > 30 && rest.len() < 100 && rest.iter().all(|r| r["trigger"] == json!({ "url-filter": ".*" })));
        assert!(last["action"]["type"] == "ignore-previous-rules" && last["trigger"]["if-domain"].as_array().unwrap().contains(&json!("*amazon.com")));
        let n = Names::read(&dir.join("pemblokir"));
        assert_eq!(n.hide(".ad-slot\n.judul\n#AD_300\n.kosong ruang", &["berita.id"]).unwrap(), ".ad-slot,#AD_300");
        assert_eq!(n.hide(".judul", &["berita.id"]).unwrap(), "");
        assert!(n.hide(".ad-slot", &["berita.id", "www.amazon.com"]).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
