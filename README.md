<p align="right"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a></p>

<p align="center"><img src="assets/icon.png" width="112" alt="Gennium icon"></p>

<h1 align="center">Gennium</h1>

<p align="center"><b>A light and safe web browser for macOS and Windows, written in Rust.</b></p>

<p align="center">
  <a href="#download"><b>Download</b></a>
  &nbsp;·&nbsp; <a href="#what-you-see">What you see</a>
  &nbsp;·&nbsp; <a href="#what-it-can-do">What it can do</a>
  &nbsp;·&nbsp; <a href="#questions">Questions</a>
  &nbsp;·&nbsp; <a href="#for-developers">For developers</a>
</p>

<table>
  <tr>
    <td width="54%"><img src="screenshot/mac-start.png" alt="Start page of Gennium on macOS: a clock, a search box, and a ringed planet over dark hills"></td>
    <td width="46%"><img src="screenshot/windows-start.png" alt="Start page of Gennium on Windows, with the same planet and hills"></td>
  </tr>
  <tr>
    <td align="center">macOS</td>
    <td align="center">Windows</td>
  </tr>
</table>

Gennium is a free browser for everyday use. It opens fast, blocks ads from the first page on, and shows in the toolbar what your browsing costs: the memory of your computer, and the CO₂ of the data you load. You do not need an account, and Gennium does not report what you do.

## Download

| Your computer | Download | You need |
| --- | --- | --- |
| Mac | [**Gennium.dmg**](https://github.com/mubaroqadb/Gennium/releases/latest/download/Gennium.dmg) | macOS 15.4 or later, Apple silicon or Intel |
| Windows | [**Gennium-Setup.exe**](https://github.com/mubaroqadb/Gennium/releases/latest/download/Gennium-Setup.exe) | 64-bit Windows 10 or 11 |
| Windows, without installing | [Gennium-Portable.zip](https://github.com/mubaroqadb/Gennium/releases/latest/download/Gennium-Portable.zip) | The same; it runs from any folder, or from a USB drive |

**On a Mac**

1. Open `Gennium.dmg` and drag Gennium onto the Applications folder.
2. Open Gennium. The first time, macOS says that it cannot check the developer, because Gennium is not registered with Apple.
3. Open System Settings, then Privacy & Security, scroll down to Security, and click **Open Anyway**. macOS asks this only once.

**On Windows**

1. Open `Gennium-Setup.exe` and click **Install now**.
2. If Windows shows "Windows protected your PC", click **More info**, then **Run anyway**. It says so because the installer has no paid certificate.
3. Windows 10 may also need the free [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) from Microsoft. Windows 11 already has it.

When Gennium opens for the first time, it asks for your language, a look, and a search engine. You can skip all of it and change it later.

## What you see

<img src="screenshot/mac-website.png" alt="A Wikipedia article open in Gennium, with the toolbar above it">

Tabs are at the top, and the address box below them takes addresses as well as words to search for. The icons inside the box open the reader view, translate the page, and save a bookmark. To the right are your extensions and two small meters:

<img align="right" width="370" src="screenshot/mac-footprint.png" alt="The menu of the carbon footprint: 0.23 grams of CO2 today from 1.5 MB of data">

- **The comet** shows how much memory Gennium uses right now. It is green while there is room and turns red near your limit. Click it to put all other tabs to sleep.
- **The leaf** shows the carbon footprint of what you loaded today. Click it for the last 30 days and for how it is calculated. On a Mac you also see the electricity the processor used, as macOS measured it.

The button with three dots opens everything else. Right-click the toolbar to choose which buttons you want to see.

<br clear="right">

<table>
  <tr>
    <td width="54%"><img src="screenshot/mac-dark.png" alt="Gennium in dark mode with its tabs on the left side"></td>
    <td width="46%"><img src="screenshot/windows-settings.png" alt="Themes and wallpapers in the settings on Windows"></td>
  </tr>
  <tr>
    <td align="center">Dark mode, with the tabs on the side</td>
    <td align="center">Themes and wallpapers in the settings</td>
  </tr>
</table>

## What it can do

**Stay light**

- Tabs you leave alone go to sleep and wake up when you return to them. You choose how much memory Gennium may use.
- The carbon footprint makes heavy pages visible.

**Read and watch**

- Reader view shows only the text of an article.
- The translator turns whole pages, or a sentence you select, into your language.
- Videos can move to a small window that stays on top.
- Downloads show their real speed, pause, and resume.

**Browse without traces**

- A **Meteor tab** closes itself after 5, 10, 30, or 60 minutes and takes its history and cookies with it.
- A private window keeps no history.

**Make it yours**

- Twelve themes, six wallpapers, your own picture, dark and light mode, tabs at the top or on the side.
- Extensions from the Chrome Web Store.
- Profiles that keep work and private life apart.
- Eight search engines. DuckDuckGo is set at first; you can add any other.
- Seven languages: English, Indonesian, Spanish, Chinese, Arabic, Vietnamese, and Russian.

**Move in**

- Bring bookmarks and history from the browser you use now.

## Safe and private

- **Ads and trackers are blocked** from the start. On a Mac, uBlock Origin Lite is included as well.
- **No usage data.** Gennium has no server that learns what you do. History, bookmarks, and settings stay on your computer.
- **Encrypted DNS**, if you want it, hides from your network which addresses you look up.
- **Websites cannot open other programs** on your Mac without a real click and your consent.
- **The source code is open**, so anyone can check all of this.

## How light it is

| | Gennium | Helium | Brave |
| --- | ---: | ---: | ---: |
| Size of the app | 18 MB | 328 MB | 641 MB |
| Time to open | 0.34 s | 0.37 s | 0.47 s |
| Memory without a website | 86 MB | 598 MB | 183 MB |
| Memory with five websites, after 1 minute | 901 MB | 881 MB | 1,125 MB |
| Memory with five websites, after 5 minutes | 730 MB | 849 MB | 1,090 MB |

Measured once, on 27 December 2026, on a Mac with an M5 Pro and 24 GB of memory. Every browser ran by itself with an empty profile. The websites were YouTube, Wikipedia, GitHub, BBC, and Kompas. [`mac/bench/ukur.py`](mac/bench/ukur.py) repeats the comparison.

## Questions

**Is it free?** Yes, and the source code is open under the MIT license.

**How exact is the carbon footprint?** The amount of data is counted, not guessed. Turning it into CO₂ is an estimate: about 148 grams for each gigabyte, for data centers, networks, and devices, after the [Sustainable Web Design Model](https://sustainablewebdesign.org/estimating-digital-emissions/) and the average electricity of the world. Use it to compare days and pages, not as an exact measurement.

**Do my Chrome extensions work?** On Windows, extensions run in the same engine as in Chrome's family of browsers. On a Mac they run in WebKit, where many work and some do not; [this list](mac/README.md#extensions-that-come-with-it) names the known ones.

**What about my passwords?** On Windows, Gennium can save them and import them from a CSV file. On a Mac, use a password manager; the first start offers Bitwarden, 1Password, and Dashlane.

**How do I get a new version?** On Windows, Gennium tells you when there is one, and installs it when you agree. On a Mac, download the new `Gennium.dmg` and replace the app.

**How do I remove it?** On Windows, through Settings, then Apps. On a Mac, drag Gennium to the Trash; its data is in the folder `~/Library/Application Support/Gennium`.

## The two editions

| | macOS | Windows |
| --- | --- | --- |
| Web engine | WebKit, part of macOS | Microsoft WebView2 (Chromium), part of Windows 11 |
| Ad blocking | Built in, plus uBlock Origin Lite | Built in |
| Passwords | A password manager as an extension | Saved by WebView2, with import from a CSV file |
| New versions | By hand | Offered by Gennium |
| Data for the carbon footprint | All connections of Gennium, counted by macOS | Pages and downloads, counted by WebView2 |

---

## For developers

The window, tabs, menus, settings, and start page are drawn by Gennium's own Rust code, which both editions share. Web pages are rendered by the engine of the system, so no engine is shipped with the browser and the program itself is about 4 MB.

### Build

You need [Rust](https://rustup.rs/). Everything is written to `dist/`.

**macOS**, with the Xcode command line tools:

```sh
mac/build.sh --test --dmg
```

This runs the tests and makes `Gennium.app` and a disk image. `--universal` builds for Apple silicon and Intel in one app. Signing is described in [`mac`](mac/README.md#build).

**Windows**, with the MSVC toolchain of Rust on 64-bit Windows:

```powershell
.\build.ps1 -Test
```

This runs the tests and makes `Gennium.exe`, `Gennium-Setup.exe`, and `Gennium-Portable.zip`. The portable zip also contains this source code, in `Gennium\source`, without the screenshots; `build.ps1` works from there too.

**The Windows browser on a Mac**, with [mingw-w64](https://www.mingw-w64.org/) and without the installer:

```sh
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu -p gennium
```

Put the `WebView2Loader.dll` that `webview2-com-sys` leaves in its build folder next to the result.

### Project layout

| Path | What it is |
| --- | --- |
| `src/` | The browser, shared by both editions: window, tabs, drawing, settings, start page, and extensions |
| `src/look.rs` | Name, colors, and page addresses |
| `src/scene.rs`, `src/sky.rs`, `src/mark.rs` | The wallpapers, and the shapes of the logo, the planet, the comet, and the leaf |
| `src/engine.rs` | WebView2 |
| `src/carbon.rs` | The carbon footprint: the model, and the totals per day |
| `src/crx.rs`, `src/ext.rs` | Extensions of the Chrome Web Store |
| `src/passwords.rs` | Import of passwords from a CSV file, on Windows |
| `src/translate.rs` | Translator for pages and selected text, contributed by [PhamTriHien](https://github.com/PhamTriHien) |
| `src/google.rs`, `src/sync.rs` | Optional sign-in with Google, and sync |
| `mac/` | The macOS edition: WebKit, AppKit, extensions that come with it, and the comparison with other browsers |
| `setup/` | The installer and uninstaller for Windows |
| `server/` | The helper for the sign-in with Google |
| `assets/` | Icons (made by `tools/icons.py`), the ad blocker, and `lang.txt` with the texts in seven languages; Russian contributed by [Voinorovskii](https://github.com/Voinorovskii) |
| `store/` | Packaging for the Microsoft Store |
| `build.ps1`, `mac/build.sh` | Build scripts for Windows and macOS |

Texts are keyed in Indonesian in the code and translated in `assets/lang.txt` as `id|en|es|zh|ar|vi|ru`. The tests check that every key is there in all seven languages. Gennium starts in English, or in Russian on a system in Russian.

### Sign-in with Google (optional)

The sign-in stays off until the address of a helper and a Client ID are filled in at the top of `src/google.rs`. Google asks for a client secret, which is neither in the app nor in this repository: the helper in [`server`](server) adds it to the token request and stores nothing. To use a Google Cloud client of your own instead, put its `google.json` beside `Gennium.exe` or in the data folder. Git ignores that file, and it is never built into the app.

### Contributing

Bug fixes, features, translations, and documentation are welcome.

1. For anything larger than a small fix, open an issue first so we can agree on the approach.
2. Fork, create a branch, and make your change. Keep it focused, in the style of the code around it.
3. Run the tests: `.\build.ps1 -Test` on Windows, `mac/build.sh --test` on macOS. A change in `src/` affects both editions.
4. Open a pull request that says what changed and why.

Contributors agree to the [Contributor License Agreement](CLA.md) with a comment in their first pull request.

## License

[MIT](LICENSE) © 2026. The ad blocker lists and uBlock Origin Lite have licenses of their own, listed in [THIRD-PARTY.md](THIRD-PARTY.md). WebView2 is made by Microsoft and governed by Microsoft's own terms.
