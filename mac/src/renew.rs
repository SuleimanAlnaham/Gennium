//! A new version takes the place of the running one. By then `src/update.rs` has downloaded its disk image and checked
//! the signature. The new app is first copied next to the old one. Then the two change places in one step of the file
//! system, so there is a whole Gennium at every moment, whatever goes wrong.
use objc2_app_kit::NSRunningApplication;
use objc2_foundation::*;
use std::ffi::{c_char, c_int, c_uint, CString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const ID: &str = "app.gennium.mac";

/// The app Gennium runs from, when it can be replaced.
pub fn place() -> Option<PathBuf> {
    let b = NSBundle::mainBundle();
    b.bundleIdentifier()?;
    Some(PathBuf::from(b.bundlePath().to_string())).filter(|a| replaceable(a))
}

/// Not on the disk image, not in the hidden folder where macOS runs an app that was never moved, and not where the user
/// may not write.
fn replaceable(app: &Path) -> bool {
    unsafe extern "C" {
        fn access(path: *const c_char, mode: c_int) -> c_int;
    }
    let Some(folder) = app.parent().and_then(text) else { return false };
    let moved = !app.components().any(|c| c.as_os_str() == "AppTranslocation");
    // 2: may write
    app.extension().is_some_and(|e| e == "app") && moved && unsafe { access(folder.as_ptr(), 2) } == 0
}

fn text(p: &Path) -> Option<CString> {
    CString::new(p.as_os_str().as_encoded_bytes()).ok()
}

/// Private windows and other profiles are programs of their own, made from the same files.
pub fn others() -> bool {
    let own = NSRunningApplication::currentApplication();
    let path = |a: &NSRunningApplication| a.bundleURL().and_then(|u| u.path());
    NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(ID))
        .iter()
        .any(|a| a.processIdentifier() != own.processIdentifier() && path(&a) == path(&own))
}

/// Copy the app out of the disk image, next to the old one.
pub fn stage(image: &Path, version: &str) -> Result<PathBuf, String> {
    stage_in(image, version, place().as_deref().and_then(Path::parent).ok_or("Gennium.app")?)
}

fn stage_in(image: &Path, version: &str, folder: &Path) -> Result<PathBuf, String> {
    let (mount, new) = (image.with_extension("isi"), folder.join(format!(".Gennium-{version}.app")));
    let detach = || run("/usr/bin/hdiutil", &["detach".as_ref(), "-quiet".as_ref(), "-force".as_ref(), mount.as_ref()]);
    if mount.exists() {
        let _ = detach(); // left behind by a Gennium that was ended halfway
    }
    let _ = std::fs::remove_dir_all(&new);
    std::fs::create_dir_all(&mount).map_err(|e| e.to_string())?;
    let quiet = ["attach", "-quiet", "-readonly", "-nobrowse", "-noautoopen", "-mountpoint"].map(Path::new);
    run("/usr/bin/hdiutil", &[&quiet[..], &[&mount, image]].concat())?;
    let done = run("/usr/bin/ditto", &[&mount.join("Gennium.app"), &new]).and_then(|_| whole(&new, version));
    let _ = detach();
    if done.is_err() {
        let _ = std::fs::remove_dir_all(&new);
    }
    done.map(|_| new)
}

/// The copy is a Gennium of this version, and nothing in it has changed since it was built.
fn whole(app: &Path, version: &str) -> Result<(), String> {
    let info = app.join("Contents/Info.plist");
    let is = |key: &str, want: &str| run("/usr/bin/plutil", &["-extract".as_ref(), key.as_ref(), "raw".as_ref(), &info]).is_ok_and(|v| v == want);
    if !is("CFBundleIdentifier", ID) || !is("CFBundleShortVersionString", version) {
        return Err(format!("Gennium {version}?"));
    }
    run("/usr/bin/codesign", &["--verify".as_ref(), "--strict".as_ref(), app]).map(|_| ())
}

/// What the program writes, or why it failed.
fn run(program: &str, args: &[&Path]) -> Result<String, String> {
    let r = Command::new(program).args(args).stdin(Stdio::null()).output().map_err(|e| format!("{program}: {e}"))?;
    let say = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    if r.status.success() { Ok(say(&r.stdout)) } else { Err(format!("{program}: {}", say(&r.stderr))) }
}

/// The new app and the old one change places. Gennium has to quit right after that: it opens again by itself, and what is
/// now the old app goes away.
pub fn start(new: &Path) -> Result<(), String> {
    let app = place().ok_or("Gennium.app")?;
    swap(new, &app).inspect_err(|_| _ = std::fs::remove_dir_all(new))?;
    let mut open = Command::new("/bin/sh");
    open.args(["-c", AFTER, "sh"]).arg(std::process::id().to_string()).arg(new).arg("-n").arg(&app);
    let mut keep = vec!["GENNIUM_DATA"];
    if cfg!(feature = "uji") {
        keep.push("GENNIUM_UJI");
        open.arg("-g"); // a script does not take the screen away from its user
    }
    for name in keep {
        if let Ok(v) = std::env::var(name) {
            open.arg("--env").arg(format!("{name}={v}"));
        }
    }
    open.arg("--args").args(std::env::args().filter(|a| a.starts_with("--profile=")));
    open.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|_| ()).map_err(|e| {
        // Nobody would open it again, so the old one takes its place back.
        let _ = swap(new, &app).map(|_| std::fs::remove_dir_all(new));
        e.to_string()
    })
}

/// $1: the program to wait for, a minute at most. $2: the old app. The rest is for `open`.
const AFTER: &str = r#"n=0
while kill -0 "$1" 2>/dev/null; do n=$((n + 1)); [ $n -lt 300 ] || exit 1; sleep 0.2; done
rm -rf "$2"; shift 2; exec /usr/bin/open "$@""#;

fn swap(a: &Path, b: &Path) -> Result<(), String> {
    unsafe extern "C" {
        fn renamex_np(from: *const c_char, to: *const c_char, flags: c_uint) -> c_int;
    }
    let (Some(a), Some(b)) = (text(a), text(b)) else { return Err("?".into()) };
    // 2: RENAME_SWAP
    if unsafe { renamex_np(a.as_ptr(), b.as_ptr(), 2) } == 0 { Ok(()) } else { Err(std::io::Error::last_os_error().to_string()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tempat() {
        let dir = std::env::temp_dir().join(format!("gennium-tempat-{}", std::process::id()));
        let hidden = dir.join("AppTranslocation/d");
        std::fs::create_dir_all(&hidden).unwrap();
        assert!(replaceable(&dir.join("Gennium.app")) && !replaceable(&dir.join("Gennium")) && !replaceable(&hidden.join("Gennium.app")));
        assert!(!replaceable(Path::new("/System/Gennium.app")) && !replaceable(Path::new("/tidak/ada/Gennium.app")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A small app stands in for Gennium, on a real disk image.
    #[test]
    fn ganti_aplikasi() {
        let dir = std::env::temp_dir().join(format!("gennium-ganti-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let make = |app: &Path, version: &str| {
            std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
            std::fs::copy("/usr/bin/true", app.join("Contents/MacOS/Gennium")).unwrap();
            let plist = format!(
                "<plist version=\"1.0\"><dict><key>CFBundleExecutable</key><string>Gennium</string><key>CFBundleIdentifier</key><string>{ID}</string>\
                 <key>CFBundleShortVersionString</key><string>{version}</string></dict></plist>"
            );
            std::fs::write(app.join("Contents/Info.plist"), plist).unwrap();
            run("/usr/bin/codesign", &["--force".as_ref(), "--sign".as_ref(), "-".as_ref(), app]).unwrap();
        };
        let image = |name: &str, from: &Path| {
            let f = dir.join(name);
            let args = ["create", "-quiet", "-ov", "-volname", "Gennium", "-format", "UDZO", "-srcfolder"].map(Path::new);
            run("/usr/bin/hdiutil", &[&args[..], &[from, &f]].concat()).unwrap();
            f
        };
        let (home, disk) = (dir.join("rumah"), dir.join("cakram"));
        let app = home.join("Gennium.app");
        make(&app, "1.0.0");
        make(&disk.join("Gennium.app"), "9.1.0");
        let good = image("baik.dmg", &disk);

        // Another version than the one that was offered, or one that was changed after it was built: nothing is left of it.
        assert!(stage_in(&good, "9.2.0", &home).is_err());
        std::fs::write(disk.join("Gennium.app/Contents/Info.plist"), std::fs::read_to_string(disk.join("Gennium.app/Contents/Info.plist")).unwrap() + " ").unwrap();
        assert!(stage_in(&image("rusak.dmg", &disk), "9.1.0", &home).is_err());
        assert!(stage_in(&dir.join("tidak-ada.dmg"), "9.1.0", &home).is_err());
        assert_eq!(std::fs::read_dir(&home).unwrap().count(), 1);

        let new = stage_in(&good, "9.1.0", &home).unwrap();
        assert!(whole(&app, "1.0.0").is_ok(), "the old one stays until the end");
        swap(&new, &app).unwrap();
        assert!(whole(&app, "9.1.0").is_ok() && whole(&new, "1.0.0").is_ok());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
