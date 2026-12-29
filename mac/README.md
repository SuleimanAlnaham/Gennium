# Gennium

<img src="icon.png" width="128" alt="Gennium icon">

A light and safe web browser for macOS with the night sky in place of a start page. The window, tabs, menus, settings, and home page are drawn by the same Rust code as in the edition for Windows, in the same colors. Web pages are rendered by WebKit, which is part of macOS.

Needs macOS 15.4 or later, on Apple silicon or Intel.

![Start page of Gennium on macOS](../docs/assets/readme/start-macos.webp)

## Build

You need [Rust](https://rustup.rs/) and the Xcode command line tools.

```sh
mac/build.sh --test
```

This runs the tests and writes `Gennium.app` to `dist/`. Drop `--test` to skip them. `--universal` builds for Apple silicon and Intel in one app (add the target once with `rustup target add x86_64-apple-darwin`), and `--dmg` also makes a disk image. The app is signed for the Mac that built it; set `GENNIUM_SIGN` to a Developer ID to sign it for others.

## Layout

| Path | What it is |
| --- | --- |
| `win/` | The part of the Win32 API that the shared code calls, on top of AppKit: windows, text boxes, timers, keyboard, and HTTP. The plain types are in `../win/`, shared with the edition for Linux |
| `src/main.rs` | Start, and the events of macOS on their way to the shared code |
| `src/gfx.rs` | Drawing with CoreGraphics and CoreText, and the SF Symbols that stand in for the icons of Windows |
| `src/engine.rs` | WebKit: pages, downloads, notifications, and the right-click menu |
| `src/webext.rs` | Chrome extensions, run by WebKit's own support for them |
| `src/renew.rs` | Puts a new version in the place of the old one |
| `src/rules.rs` | Turns the ad blocker package into a WebKit content rule list |
| `../src/webkit.rs`, `../src/socks.rs` | Scripts for pages, and encrypted DNS through a proxy inside Gennium; both shared with the edition for Linux |
| `src/keys.rs`, `src/menu.rs` | Mac shortcuts and the menu bar |
| `src/bundle.rs`, `ekstensi/` | Extensions that come with the app: uBlock Origin Lite |
| `ekstensi.js` | Functions of Chrome that WebKit does not have, added to every extension |
| `bench/ukur.py` | Compares start, memory, and processor use with Helium and Brave |
| `bench/ekstensi.py` | Shows whether extensions of the Chrome Web Store run here |
| `lang.txt` | Words that only exist here |
| `icon.png` | The icon, drawn by the test `ikon_aplikasi` in `src/gfx.rs` |

Files in `../src` are shared. Name, colors, and page addresses of all editions are in `../src/look.rs`. Where the systems differ, the shared files say `#[cfg(target_os = "macos")]`. Scripts that run on web pages are taken from `../src/engine.rs` by `build.rs`, so they exist only once.

## Extensions that come with it

Every new profile gets [uBlock Origin Lite](https://github.com/uBlockOrigin/uBOL-home) once, from the package in `ekstensi/`. It can be switched off or removed like any other, and new versions come from the Chrome Web Store. Its lists EasyList and EasyPrivacy stay off while Gennium blocks ads itself, because Gennium has the same two; see `admin` in `../src/crx.rs`. The older uBlock Origin needs to look at every request while it is under way, which WebKit does not allow. To renew the package, replace the `.crx` file under the same name.

The welcome offers password managers from the Chrome Web Store; they are downloaded only when chosen. They are the entries of the kind `passwords` in `../extensions/`. Before one is added, `python3 mac/bench/ekstensi.py ID` has to show its background running and its window filled. Known not to work yet:

- Proton Pass: its background runs, but does not answer its window.
- KeePassXC: needs its program on the Mac, and Gennium has no connection to other programs.
- iCloud Passwords: macOS only lets browsers with the entitlement `com.apple.developer.web-browser.public-key-credential` start Apple's helper.

## Staying light

- A sleeping page keeps nearly all of its memory in WebKit. So above the memory limit in the settings, Gennium lets go of the tabs that were left alone longest, after three minutes. They come back with their history and scroll position. A tab in which something was typed stays.
- A frozen page must not be told to load, stop, or run a script: WebKit ends the whole program. `Inner::frozen` in `src/engine.rs` guards every such call. New ones need the same guard; the command `usik` in `src/uji.rs` tries them all.
- Traffic for the carbon footprint is read from `nettop`, the only program that macOS lets see every connection of WebKit. It is asked for one short look at a time, every 8 seconds while pages load and once a minute while nothing moves; see `traffic` in `src/engine.rs`. The counters of the kernel that `netstat` prints leave out QUIC and count received bytes twice.
- The names of ad boxes are kept once, in `src/rules.rs`. Pages ask about the names they have, instead of carrying 13,000 style rules each.

Measure changes with `mac/build.sh --uji` and then `python3 mac/bench/ukur.py gennium --situs`.

## New versions

The button in the offer of a new version replaces the app; see `src/renew.rs`. The disk image has to carry the signature of the releases. Its app is copied next to the old one, has to be the version that was offered, and needs an unbroken seal. Then the two change places in one step and Gennium opens again. Other profiles and private windows have to be closed first, because they run from the same files.

The button leads to the download page when the app is still on the disk image or in a folder the user may not write to, and after an attempt that failed.

To try it, build with `--uji` and two settings: `GENNIUM_UJI_UPDATE`, the address of a server of your own that ends with `/`, and `GENNIUM_UJI_KUNCI`, the public half of a key of your own. The server needs `latest`, in the form of the API of GitHub, the disk image, and its signature.

## Staying safe

- An address for another program, such as `mailto:`, only leaves Gennium after a real click, from the page itself and not from a frame on it, and after a question. A script can imitate a click, so `navigationType` is no proof; see `outside` in `src/engine.rs`.
- A site asked for without encryption is tried with it first, and opens without only when the user agrees; see `../src/climb.rs`.
- With encrypted DNS, Gennium's own requests go through the same proxy as the pages; see `PROXY` in `win/src/net.rs`. A name that cannot be looked up that way is not asked for in the open.
- The first page waits until the block lists are ready; see `Gate` in `../src/webkit.rs`. While WebKit compiles them for the first time, a short list stands in: `FIRST` in `src/rules.rs`.
- Extension packages need good signatures, from the store as well as from a file; see `genuine` in `../src/crx.rs`.
- Logos of websites are opened by a process of their own that can read nothing but the libraries of macOS, and answers with plain pixels; see `../src/logo.rs`. In a build with `--uji`, `printf sekat | Gennium --logo` shows what it can reach.
- Websites only reach those pages of an extension that it offers to them.
- From its second dialog on, a site can be silenced. Dialogs of tabs in the background wait until the tab is opened.

`src/uji.rs` lists the commands for checking such things by script.

## Not the same as on Windows

- Passwords are not imported or stored by Gennium.
- "Reduce SSD writes" and "Hardware acceleration" are left out, because WebKit decides both by itself.
- Websites can show notifications while they are open, but their background workers cannot.
- Extensions need to work with WebKit. `ekstensi.js` stands in for some functions of Chromium; notifications of extensions are not shown.
- The welcome also offers to install a password manager.

## License

[Apache License 2.0](../LICENSE). Parts by others are listed in [THIRD-PARTY.md](../THIRD-PARTY.md).
