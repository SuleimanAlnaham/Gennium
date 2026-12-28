# Contributing to Gennium

Thanks for wanting to help. Bug fixes, features, translations, and documentation are all welcome. Gennium is licensed under the [Apache License 2.0](LICENSE). Contributors also agree to the [Contributor License Agreement](CLA.md) (CLA).

## Before you start

For anything larger than a small fix, open an issue first so we can agree on the approach before you spend time on it.

## Making a change

1. Fork this repository and create a branch for your change.
2. Build and test. The tests must pass.

   On macOS, with [Rust](https://rustup.rs/) and the Xcode command line tools:
   ```sh
   mac/build.sh --test
   ```
   On 64-bit Windows, with the MSVC toolchain of Rust:
   ```powershell
   .\build.ps1 -Test
   ```
   A change in `src/` affects both editions. With [mingw-w64](https://www.mingw-w64.org/), a Mac can check the Windows browser too: `cargo check --target x86_64-pc-windows-gnu -p gennium`.
3. Keep the change focused, and match the style of the surrounding code.
4. Open a pull request that says what changed and why.
5. In your first pull request, agree to the [CLA](CLA.md) with this comment: `I have read the Gennium CLA, version 1.0, and I agree to it.` You keep the copyright to your work.

## Project layout

| Path | What it is |
| --- | --- |
| `src/` | The browser, shared by both editions: window, tabs, drawing, settings, start page, and extensions |
| `src/look.rs` | Name, colors, and page addresses |
| `src/scene.rs`, `src/sky.rs`, `src/orbs.rs`, `src/mark.rs` | The wallpapers, the sky above the built-in pages, and the shapes of the logo, the comet, and the leaf |
| `src/engine.rs` | WebView2 |
| `src/climb.rs`, `src/doh.rs` | HTTPS first, and encrypted DNS |
| `src/icon.rs`, `src/logo.rs` | Logos of websites, and the locked process that opens them |
| `src/carbon.rs` | The carbon footprint: the model, and the totals per day |
| `src/crx.rs`, `src/ext.rs` | Extensions of the Chrome Web Store |
| `src/passwords.rs` | Import of passwords from a CSV file, on Windows |
| `src/translate.rs` | Translator for pages and selected text, contributed by [PhamTriHien](https://github.com/PhamTriHien) |
| `src/google.rs`, `src/sync.rs` | Optional sign-in with Google, and sync; off until a Client ID and the address of a helper are filled in |
| `mac/` | The macOS edition: WebKit, AppKit, and the comparison with other browsers; see [its own page](mac/README.md) |
| `setup/` | The installer and uninstaller for Windows |
| `server/` | The helper for the sign-in with Google |
| `assets/` | Icons (made by `tools/icons.py`), the ad blocker, and the texts of the interface |
| `store/` | Packaging for the Microsoft Store |
| `docs/` | The README in other languages, and its pictures |

## Translations

The texts of the interface are in `assets/lang.txt`, and those that only exist on macOS in `mac/lang.txt`. Every text is one line with 23 columns; the first line of the file names them. The first column is Indonesian and the key used in the code. Keep the number and the order of the `{}` placeholders the same in all columns; the tests check their number. The Russian texts were first contributed by [Voinorovskii](https://github.com/Voinorovskii).

The README is in `docs/i18n/`, one file per language.

## Releases

Renew the lists of the ad blocker first: `python3 tools/filters.py easylist.txt easyprivacy.txt assets/blocker.zip`, with both files from [easylist.to](https://easylist.to/). On macOS uBlock Origin Lite leaves these two lists to Gennium.

Gennium only offers a new version when its file is signed. `tools/sign.sh VERSION FILE` makes `FILE.sig` for `Gennium-Setup.exe` and `Gennium.dmg`; both signatures are uploaded with the release. The key is in the Keychain of the one who publishes and nowhere else, `KEY` in `src/update.rs` is its public half.

## Security

Please do not open a public issue for a security problem. Report it privately to the owner of the project instead.
