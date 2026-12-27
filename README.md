<p align="right"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a></p>

<p align="center"><img src="assets/icon.png" width="112" alt="Gennium icon"></p>

<h1 align="center">Gennium</h1>

<p align="center"><b>A light and safe web browser for macOS and Windows, written in Rust.</b></p>

<p align="center">
  <a href="#build">Build</a>
  &nbsp;·&nbsp; <a href="mac/README.md">More about the macOS edition</a>
  &nbsp;·&nbsp; <a href="#contributing">Contributing</a>
</p>

<table>
  <tr>
    <td width="54%"><img src="screenshot/mac-start.png" alt="Start page of Gennium on macOS, with a ringed planet over dark hills"></td>
    <td width="46%"><img src="screenshot/windows-start.png" alt="Start page of Gennium on Windows, with the same planet and hills"></td>
  </tr>
  <tr>
    <td align="center">macOS</td>
    <td align="center">Windows</td>
  </tr>
</table>

The window, tabs, menus, settings, and start page of Gennium are drawn by its own Rust code, which both editions share. Web pages are rendered by the engine of the system: WebKit on macOS and Microsoft WebView2 (Chromium) on Windows. No engine has to be shipped with the browser, so the program itself is about 4 MB.

## Features

- **Memory you can see.** The toolbar shows how much memory is in use. Tabs left alone go to sleep, and above a limit of your choice (800 MB at first) other tabs go to sleep right away.
- **Meteor tab.** A private tab that closes itself after 5, 10, 30, or 60 minutes and takes its history and cookies with it.
- **Extensions** from the Chrome Web Store.
- **Eight search engines**, with DuckDuckGo, Kagi, and Startpage at the top of the list, or any other by its address.
- **Tools for pages:** reader view, translator, video in a small window, and downloads that pause and resume.
- **A window that fits you:** vertical tabs, profiles, 12 themes, 6 wallpapers, dark and light mode, and shortcuts you can change.
- **Moving in:** bookmarks and history from another browser, or bookmarks from an HTML file.
- **Seven languages:** English, Indonesian, Spanish, Chinese, Arabic, Vietnamese, and Russian.

## Safe

- **Ads and trackers are blocked** from the first page on.
- **No usage data.** Gennium itself reports nothing, and it works without an account.
- **Encrypted DNS** inside Gennium, if you want it: Google, Cloudflare, Quad9, AdGuard, OpenDNS, CleanBrowsing, or a server of your own.
- **Logos of bookmarks** come straight from their websites, with no service in between that could see your list.
- **On macOS**, a website can only open another program after a real click and your consent, and an extension is only installed when its signature is good. [More about this](mac/README.md#staying-safe).

## The two editions

| | macOS | Windows |
| --- | --- | --- |
| Needs | macOS 15.4 or later, on Apple silicon or Intel | 64-bit Windows 10 or 11 with the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/), which Windows 11 includes |
| Web engine | WebKit | WebView2 (Chromium) |
| Ad blocking | Built in, plus uBlock Origin Lite | Built in |
| Passwords | Password manager as an extension; the welcome offers Bitwarden, 1Password, and Dashlane | Kept by WebView2, with import from a CSV file |
| Comes as | `Gennium.app` or a disk image | Installer, portable zip, or a single program |

<table>
  <tr>
    <td width="54%"><img src="screenshot/mac-website.png" alt="A Wikipedia article open in Gennium on macOS"></td>
    <td width="46%"><img src="screenshot/windows-settings.png" alt="Themes and wallpapers in the settings on Windows"></td>
  </tr>
  <tr>
    <td align="center">A website on macOS</td>
    <td align="center">Themes and wallpapers on Windows</td>
  </tr>
</table>

<p align="center"><img src="screenshot/windows-setup.png" alt="The installer for Windows: ready, at work, and done"></p>
<p align="center">The installer for Windows, from start to finish</p>

## How light it is

| | Gennium | Helium | Brave |
| --- | ---: | ---: | ---: |
| Size of the app | 14 MB | 328 MB | 641 MB |
| Time to open | 0.34 s | 0.37 s | 0.47 s |
| Memory without a website | 86 MB | 598 MB | 183 MB |
| Memory with five websites, after 1 minute | 901 MB | 881 MB | 1,125 MB |
| Memory with five websites, after 5 minutes | 730 MB | 849 MB | 1,090 MB |

Measured once, on 27 December 2026, on a Mac with an M5 Pro and 24 GB of memory. Every browser ran by itself with an empty profile. The websites were YouTube, Wikipedia, GitHub, BBC, and Kompas. Memory is the footprint shown by Activity Monitor, summed over all processes of a browser. [`mac/bench/ukur.py`](mac/bench/ukur.py) repeats the comparison.

## Build

You need [Rust](https://rustup.rs/). Everything is written to `dist/`.

### macOS

With the Xcode command line tools:

```sh
mac/build.sh --test --dmg
```

This runs the tests and makes `Gennium.app` and a disk image. Leave out `--test` or `--dmg` if you do not need them. `--universal` builds for Apple silicon and Intel in one app. Signing is described in [`mac`](mac/README.md#build).

### Windows

With the MSVC toolchain of Rust on 64-bit Windows:

```powershell
.\build.ps1 -Test
```

This runs the tests and makes `Gennium.exe`, `Gennium-Setup.exe`, and `Gennium-Portable.zip`. Leave out `-Test` to skip the tests. The portable zip also contains this source code, in `Gennium\source`, without the screenshots; `build.ps1` works from there too.

### The Windows browser on a Mac

With [mingw-w64](https://www.mingw-w64.org/), a Mac can check and build the browser for Windows, without the installer:

```sh
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu -p gennium
```

Put the `WebView2Loader.dll` that `webview2-com-sys` leaves in its build folder next to the result.

## Project layout

| Path | What it is |
| --- | --- |
| `src/` | The browser, shared by both editions: window, tabs, drawing, settings, start page, and extensions |
| `src/look.rs` | Name, colors, and page addresses |
| `src/scene.rs`, `src/sky.rs`, `src/mark.rs` | The wallpapers, and the shapes of the logo, the planet, and the comet |
| `src/engine.rs` | WebView2 |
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

Texts are keyed in Indonesian in the code and translated in `assets/lang.txt` as `id|en|es|zh|ar|vi|ru`. The tests check that every key is there in all seven languages. On a system in Russian the first start is in Russian, otherwise in English.

## Contributing

Bug fixes, features, translations, and documentation are welcome.

1. For anything larger than a small fix, open an issue first so we can agree on the approach.
2. Fork, create a branch, and make your change. Keep it focused, in the style of the code around it.
3. Run the tests: `.\build.ps1 -Test` on Windows, `mac/build.sh --test` on macOS. A change in `src/` affects both editions.
4. Open a pull request that says what changed and why.

Contributors agree to the [Contributor License Agreement](CLA.md) with a comment in their first pull request.

## Sign-in with Google (optional)

Gennium works without an account. The sign-in stays off until the address of a helper and a Client ID are filled in at the top of `src/google.rs`. Google asks for a client secret, which is neither in the app nor in this repository: the helper in [`server`](server) adds it to the token request and stores nothing. To use a Google Cloud client of your own instead, put its `google.json` beside `Gennium.exe` or in the data folder. Git ignores that file, and it is never built into the app.

## License

[MIT](LICENSE) © 2026. The ad blocker lists and uBlock Origin Lite have licenses of their own, listed in [THIRD-PARTY.md](THIRD-PARTY.md). WebView2 is made by Microsoft and governed by Microsoft's own terms.
