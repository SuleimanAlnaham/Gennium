use super::*;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

/// The public half of a key that was thrown away, and two catalogs it signed: number 7, and number 8 with a day in the past.
const TRIED: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEgECNsxtCsPIaXqkdvpNxzF3rb5HBkrySiEfRMZQrcl9wAe2cJ0AJgFMF2SYM9rrmJWbU1KqKGCsjmYKM29O2oA==";
const SEVEN: (&str, &str) = (
    r#"{"number":7,"made":"2026-12-28","until":"2099-01-01","list":[{"id":"nngceckbapebfimnlniiiahkandclblb","name":"Contoh","by":"Pembuat","about":{"en":"Keeps passwords","id":"Menyimpan kata sandi"},"from":"chrome","source":"https://contoh.test/","works":{"windows":"yes","macos":"yes","linux":"yes"},"tried":{"version":"1.2","sha256":"7755d70c2970a14b8a6fbdb768dadf252ab813990c112ba47d2b368410603f84","date":"2026-12-28"},"may":["storage"]}],"bad":[{"id":"aeblfdkhhhdcdjpifhhbdiojplfjncoa","name":"Penyusup","why":{"en":"Sends passwords to somebody else","id":"Mengirim kata sandi ke orang lain"},"source":"https://lapor.test/1"}]}"#,
    "7 MEUCIQCr6z9/ZeT0Uz7YpnOJCffSHQScs+wHhIUW663DE4RlwAIgaYgRPR0cZZJ7oWc5tawDJ9TevNmVKrK6HORs3qUPfXc=",
);
const EIGHT: (&str, &str) = (
    r#"{"number":8,"made":"2026-12-28","until":"2026-12-01","list":[{"id":"nngceckbapebfimnlniiiahkandclblb","name":"Contoh","by":"Pembuat","about":{"en":"Keeps passwords","id":"Menyimpan kata sandi"},"from":"chrome","source":"https://contoh.test/","works":{"windows":"yes","macos":"yes","linux":"yes"},"tried":{"version":"1.2","sha256":"7755d70c2970a14b8a6fbdb768dadf252ab813990c112ba47d2b368410603f84","date":"2026-12-28"},"may":["storage"]}],"bad":[{"id":"aeblfdkhhhdcdjpifhhbdiojplfjncoa","name":"Penyusup","why":{"en":"Sends passwords to somebody else","id":"Mengirim kata sandi ke orang lain"},"source":"https://lapor.test/1"}]}"#,
    "8 MEQCIBJd0AsKl4p7MG1swJya/2g+BE6/Ah2IykOiHzVmMrUZAiBPAK9DhQy5GtoDRtvM/Jon0RyXVpumFcLduXXDVzWc5g==",
);

#[test]
fn katalog_bawaan() {
    let c = read(KEY, OWN.0, OWN.1).unwrap();
    assert!(c.number > 0 && c.list.iter().any(|e| e.name == "uBlock Origin Lite") && c.list.iter().filter(|e| e.kind == "passwords").count() >= 3);
    for e in &c.list {
        assert!(crate::crx::meant(&e.id).is_some() && !e.about().is_empty() && !e.tried.version.is_empty() && e.source.starts_with("https://"), "{}", e.name);
        assert!(e.works() != Works::Part || !e.note().is_empty(), "{}", e.name);
    }
}

#[test]
fn mencari() {
    let c = read(TRIED, SEVEN.0.as_bytes(), SEVEN.1).unwrap();
    let n = |t: &str| c.find(t).len();
    assert_eq!((n(""), n("contoh"), n("PEMBUAT pass"), n("contoh lain")), (1, 1, 1, 0));
    assert_eq!(n("https://chromewebstore.google.com/detail/contoh/nngceckbapebfimnlniiiahkandclblb?hl=id"), 1);
    assert_eq!((n("nngceckbapebfimnlniiiahkandclblb"), n("aeblfdkhhhdcdjpifhhbdiojplfjncoa")), (1, 0));
    assert_eq!((c.old("2099-01-01"), c.old("2099-01-02")), (false, true));
}

#[test]
fn berbahaya_dan_sudah_dicoba() {
    let c = read(TRIED, SEVEN.0.as_bytes(), SEVEN.1).unwrap();
    let (own, bad) = ("nngceckbapebfimnlniiiahkandclblb", "aeblfdkhhhdcdjpifhhbdiojplfjncoa");
    assert!(c.bad(own).is_none() && c.bad(bad).is_some_and(|b| b.why().ends_with("\nhttps://lapor.test/1")));
    let sum: String = sha256(b"paket").iter().map(|b| format!("{b:02x}")).collect();
    assert!(c.tried(own, &sum) && !c.tried(bad, &sum) && !c.tried(own, "") && !c.tried(own, &sum[1..]));
    // The list may be missing, as in the catalogs of older versions.
    assert!(serde_json::from_str::<Catalog>(r#"{"number":1,"made":"","until":"","list":[]}"#).is_ok_and(|c| c.bad(bad).is_none()));
}

/// A fake server replaces GitHub. Only a catalog that is signed, newer, and still good is taken.
#[test]
fn katalog_baru() {
    let srv = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/", srv.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(Vec::<String>::new()));
    let seen = asked.clone();
    std::thread::spawn(move || {
        for c in srv.incoming() {
            let mut c = c.unwrap();
            let mut b = [0u8; 2048];
            let n = c.read(&mut b).unwrap();
            let path = String::from_utf8_lossy(&b[..n]).split(' ').nth(1).unwrap().to_string();
            seen.lock().unwrap().push(path.clone());
            let body = match path.as_str() {
                "/baik/catalog.sig" | "/diubah/catalog.sig" => SEVEN.1.to_string(),
                "/baik/catalog-7.json" | "/naik/catalog-9.json" => SEVEN.0.to_string(),
                "/diubah/catalog-7.json" => SEVEN.0.replace("Contoh", "Cantoh"),
                "/naik/catalog.sig" => SEVEN.1.replacen('7', "9", 1),
                "/lewat/catalog.sig" => EIGHT.1.to_string(),
                "/lewat/catalog-8.json" => EIGHT.0.to_string(),
                _ => String::new(),
            };
            write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        }
    });
    let get = |from: &str, have: u64| fetch(TRIED, &format!("{base}{from}/"), have, "2026-12-28").map(|r| r.0.len());
    assert_eq!(get("baik", 6), Some(SEVEN.0.len()));
    // The same number and a smaller one: only the signature file is looked at.
    asked.lock().unwrap().clear();
    assert_eq!((get("baik", 7), get("baik", 8)), (None, None));
    assert_eq!(asked.lock().unwrap().as_slice(), ["/baik/catalog.sig", "/baik/catalog.sig"]);
    assert_eq!((get("diubah", 6), get("naik", 7), get("lewat", 7), get("kosong", 0)), (None, None, None, None));
    // The past one is refused for its day alone.
    assert!(read(TRIED, EIGHT.0.as_bytes(), EIGHT.1).is_some_and(|c| c.old("2026-12-28") && !c.old("2026-11-30")));
    // Signed, but not with the key of Gennium.
    assert!(read(KEY, SEVEN.0.as_bytes(), SEVEN.1).is_none());
}

/// What is kept on disk counts only when it is newer than the catalog in Gennium and still has its signature.
#[test]
fn katalog_di_disk() {
    let dir = std::env::temp_dir().join(format!("gennium-uji-toko-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let own = open(&dir).number;
    std::fs::write(dir.join(FILES.0), SEVEN.0).unwrap();
    std::fs::write(dir.join(FILES.1), SEVEN.1).unwrap();
    assert_eq!(open(&dir).number, own);
    std::fs::write(dir.join(FILES.0), OWN.0).unwrap();
    std::fs::write(dir.join(FILES.1), OWN.1).unwrap();
    assert_eq!(open(&dir).number, own);
    std::fs::remove_dir_all(&dir).unwrap();
}
