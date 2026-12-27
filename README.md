<p align="right"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a></p>

<p align="center"><img src="assets/icon.png" width="112" alt="Gennium icon"></p>

<h1 align="center">Gennium</h1>

<p align="center"><b>Source code of Gennium — a lightweight web browser for Windows 10 and 11, written in Rust.</b></p>

<p align="center">
  <a href="mac/README.md"><b>Edition for macOS</b></a>
  &nbsp;·&nbsp; <a href="#contributing">Contributing</a>
</p>

Gennium is a free, lightweight web browser for Windows. The whole app — window, tabs, menus, settings, home page — is native Rust, about 1.4 MB. Web pages are rendered by Microsoft's WebView2 (Chromium), which Windows 11 already includes, and the web engine only starts when you open a website.

This repository holds the full source of both editions. The one for macOS, on WebKit, is described in [`mac`](mac/README.md).

## Build

You need [Rust](https://rustup.rs/) with the MSVC toolchain on 64-bit Windows.

```powershell
.\build.ps1 -Test
```

This runs the tests and writes `Gennium.exe`, `Gennium-Setup.exe`, and `Gennium-Portable.zip` to `dist\`. Drop `-Test` to skip the tests. The portable zip also contains this source code, in `Gennium\source`, without the screenshots; `build.ps1` works from there too. To build just the browser binary:

```powershell
cargo build --release -p gennium
```

On a Mac with [mingw-w64](https://www.mingw-w64.org/), this checks and builds the browser as well, without the installer:

```sh
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu -p gennium
```

The result needs the `WebView2Loader.dll` that `webview2-com-sys` puts into its build folder next to it.

## Project layout

| Path | What it is |
| --- | --- |
| `src/` | The browser: window, tabs, UI drawing, settings, home page, extensions |
| `src/engine.rs` | WebView2 integration (the Chromium web engine) |
| `src/crx.rs`, `src/ext.rs` | Chrome Web Store extensions (CRX3 download and management) |
| `src/passwords.rs` | Import of passwords from a CSV file into the profile's own encrypted store |
| `src/translate.rs` | Page translator and quick translate, contributed by [PhamTriHien](https://github.com/PhamTriHien) |
| `src/google.rs`, `src/sync.rs` | Optional Google sign-in (OAuth) and sync |
| `setup/` | The installer and uninstaller (one self-drawn exe) |
| `src/scene.rs`, `src/sky.rs`, `src/mark.rs` | The wallpapers, and the shapes of the logo, the planet, and the comet |
| `assets/` | Icon (made by `tools/icons.py`) and `lang.txt` (the seven-language string table; Russian contributed by [Voinorovskii](https://github.com/Voinorovskii)) |
| `store/` | Microsoft Store packaging |
| `build.ps1` | Builds the browser, the installer, and the portable zip into `dist\` |

Interface strings are keyed in Indonesian in the code and translated in `assets/lang.txt` as `id|en|es|zh|ar|vi|ru`. The Russian interface is selected automatically on Russian Windows during the first launch; otherwise English is used until the user chooses another language. The tests check that every key is present in all seven languages.

## Contributing

Contributions are welcome — bug fixes, features, translations, and documentation.

1. Open an issue first for anything larger than a small fix, so we can agree on the approach.
2. Fork, create a branch, and make your change. Keep it focused.
3. Run `.\build.ps1 -Test` and make sure the tests pass.
4. Open a pull request describing what changed and why.

Please keep the code style consistent with what is already there. Contributors agree to the [Contributor License Agreement](CLA.md) with a comment in their first pull request.

## Google sign-in (optional)

Google asks for a client secret when Gennium signs in. The secret is not in the app or in this repository: a small helper in [`server`](server) adds it to the token request and stores nothing. Sign-in stays off until the address of a helper and a Client ID are filled in at the top of `src/google.rs`. To use your own Google Cloud client instead, put its `google.json` beside `Gennium.exe` or in the data folder. That file is git-ignored and is never built into the app.

## License

[MIT](LICENSE) © 2026. The [CLA](CLA.md) applies to contributors only.

Gennium renders pages with Microsoft WebView2, which is made by Microsoft and governed by Microsoft's own terms.
