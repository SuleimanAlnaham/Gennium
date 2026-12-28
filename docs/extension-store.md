# A store of our own

Design for an extension store that belongs to Gennium, while every extension of the Chrome Web Store stays one click away.

The work is split into [four steps](#steps).

## Why

Gennium installs extensions from the Chrome Web Store today. That gives a huge choice, but it leaves three questions open that only Gennium can answer:

- **Does it work here?** On macOS extensions run in WebKit, where many work and some do not. The Chrome Web Store cannot say which.
- **Is the new version safe?** In December 2024, after a phishing mail, attackers published a harmful version of the Cyberhaven extension. It passed the review of the store and was online [for 25 hours](https://securityaffairs.com/172491/hacking/chrome-browser-extensions-compromise.html), long enough to reach the browsers that update by themselves.
- **Where can an author publish without a Google account?** So far only as a file that people have to find and load themselves.

A store of our own answers them. It cannot replace the choice of the big one, so it does not try to.

## What people see

![The store page: a search box, five extensions with a source and a note on whether they work here, and a row that leads to the Chrome Web Store](assets/store/list.webp)

*A sketch. The entries are examples.*

One page, `gennium://store`, drawn by Gennium itself like the other built-in pages. One search box covers both sources:

| You do this | You get this |
| --- | --- |
| Type a word | Entries of Gennium's catalog, while you type. The search runs on your computer |
| Press Enter, or click the last row | The Chrome Web Store with the same words, in a tab. **Install in Gennium** works there as it does now |
| Paste an address or an id of the Chrome Web Store | The details of that extension, without opening the site |

The Chrome Web Store has [an interface for publishing](https://developer.chrome.com/docs/webstore/api) but none for searching, so its results are not copied into the page. A copy taken from the website would break with every change there.

A click on an entry shows what counts before installing: where it comes from, what it may do, and what was found out about it on this system.

![The details of one extension: source, permissions, a note on what does not work, how new versions arrive, and a link to the source code](assets/store/details.webp)

**Extensions** in the menu keeps showing what is installed. Its button "Chrome Web Store" becomes "Store", and "Installed" on the store page leads back. The welcome takes its password managers from the catalog instead of a list in the code.

## Two sources, one way in

| | Hosted by Gennium | Chrome Web Store, in the catalog | Chrome Web Store, everything else |
| --- | --- | --- | --- |
| Who picked it | A person, after a pull request | A person, after a pull request | You |
| Package comes from | The releases of Gennium on GitHub | Google, as now | Google, as now |
| Tried in Gennium | Yes | Yes | No, and the page says so |
| New versions | With the catalog, after a check | From Google, after a waiting time | From Google, after a waiting time |

```mermaid
flowchart LR
  A[Pull request with one entry] --> B[Automatic checks]
  B --> C[A person tries it]
  C --> D[Catalog, signed on the Mac of the maintainer]
  D --> E[GitHub release]
  E --> F[Gennium]
  G[Chrome Web Store] --> F
  F --> H[Signature, id, permissions]
  H --> I[Question to the user]
  I --> J[Installed]
```

From the package on, both sources take the road that exists: `crx::checked` compares the id with the key and checks every signature, `crx::read` lists the permissions, and the user is asked. Only the place of the download differs.

## The catalog

One file that every Gennium downloads whole. The one that is new when Gennium is built comes with it, so the page also opens without a network. Nobody has to run a server, and nobody learns what is searched for. Package managers such as [F-Droid](https://f-droid.org/en/docs/All_our_APIs/) work the same way.

It is built from one small file per extension in a new folder `extensions/`, named after the id:

| Field | Meaning |
| --- | --- |
| `name`, `by`, `about` | Name, author, and one sentence, in English and optionally in the other languages of Gennium |
| `from` | `chrome` or `gennium` |
| `works` | For `windows`, `macos`, and `linux`: `yes`, `part`, or `no`. A system that is not named was not tried |
| `note` | One sentence on what does not work, required for `part` |
| `tried` | The version that was tried, its SHA-256, and the date |
| `may` | The permissions of that version |
| `kind` | `passwords` for password managers, which the welcome offers |
| `source` | Address of the source code, or of its maker; the source code is required for `gennium` |
| `package` | Only for `gennium`: address and size of the package |

The catalog adds three things of its own: a **number** that only grows, a date **until** which it may be used, and a list of **bad** extensions. Each of those has a file of its own in `extensions/bad/`, named after the id, with its `name`, `why` in one sentence, and as `source` the address of a report.

Google's answer about new versions names the SHA-256 of the package. So Gennium can tell whether the version on offer is exactly the one that was tried, and the page says "newer than the one that was tried" when it is not.

**Where it lives.** In a release named `extensions` of this repository, next to the hosted packages. GitHub sets [no limit on the traffic](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases) of releases, and allows 1,000 files in each, which is enough for some 400 hosted extensions in two versions. The release is marked as a pre-release, because the search for new versions of Gennium asks for the latest one, and [pre-releases do not count there](https://docs.github.com/en/rest/releases/releases).

**When it is fetched.** Once a day, before the search for new versions of extensions, and under the same setting. First only the signature file, `catalog.sig`, which holds the number; the catalog, `catalog-NUMBER.json`, follows only when it is new. Without that setting Gennium still looks through the catalog it has for harmful extensions, and asks nobody.

**What it costs.** The aim is less than 300 KB for 300 entries. It is read from disk when the page opens and let go of when the page closes.

## Staying safe

The rule for updates of Gennium holds here too: whoever takes over the GitHub account must not be able to send anything to users. So the catalog is signed on the Mac of the maintainer, with a key that is not on GitHub, and Gennium ignores a catalog without a good signature. It is a key of its own, because it is used more often than the one for releases.

| What could happen | What stops it |
| --- | --- |
| The GitHub account is taken over | The signature of the catalog |
| Somebody serves an old catalog with a known weakness | The number: a smaller one than the last is refused |
| Somebody keeps users from getting a new catalog | The date: after it, hosted extensions are neither installed nor renewed, and the page says so |
| A hosted package is exchanged | Its SHA-256 in the catalog, and the signature of its author |
| The account of an author is stolen | Hosted: a person looks at every version. Chrome Web Store: the waiting time |
| An extension turns out to be harmful | The list of bad extensions. Gennium switches it off, wherever it came from, and says why |
| A pull request tries to attack the checks | They only read packages and never run them, and they have no secrets |

The second and the third are the rollback and freeze attacks that [The Update Framework](https://theupdateframework.github.io/specification/latest/) describes. One key and one file are enough to answer them here.

**The waiting time.** A new version from the Chrome Web Store is installed three days after Gennium first saw it. It is installed at once when the catalog has tried exactly that version, or when the user asks for it on the Extensions page. When yet another version takes its place meanwhile, the time starts again, for two weeks at most, so that extensions with frequent versions are renewed as well. Until then the package is not even downloaded, and the Extensions page says how long it waits. The price is that a repaired weakness also takes three days, unless one of the two happens.

**Harmful extensions.** Gennium switches them off and says why, with the address of the report. They cannot be switched on or installed while they are on the list, whether they came from the store, a file, or a folder, and they get no new versions. When an entry is taken off the list, the extension stays off until the user switches it on.

Unchanged: a version that asks for more permissions waits until the user agrees, and extensions do not run in private windows.

## Publishing here

For authors it takes one pull request with one file, as in the [registry of the Zed editor](https://zed.dev/docs/extensions/publishing/publishing-guide). No account besides GitHub, no fee.

1. The author signs the package with a key of their own and attaches it to a release of their repository.
2. They open a pull request that adds `extensions/<id>.json`. A new version is another pull request that changes the same file.
3. A workflow checks: one entry per pull request, Manifest V3, the id belongs to the key, the signatures are good, the SHA-256 fits, the size is below the limit. It prints the permissions, and for a new version what has been added.
4. A person reads the code that has changed and tries the extension.
5. After the merge, the maintainer runs one command that copies the package, builds the catalog, signs it, and uploads the signature last, so that it never names a file that is not there.

What gets in: the source is public and the package can be built from it, it asks only for the permissions it needs, and it does what its sentence says. Entries for extensions of the Chrome Web Store need only step 2 and a try.

There are no stars, comments, or numbers of downloads. They would need accounts and a server.

## Privacy

| Who | Learns |
| --- | --- |
| Nobody | What you search for in the catalog, and which entries you open |
| GitHub | That a Gennium fetched the catalog, as with the search for new versions, and which hosted package was downloaded |
| Google | As now: the pages of the Chrome Web Store you open and the words you search for there, and the ids of the extensions from there when they are installed or looked up for new versions |

[Helium](https://github.com/imputnet/helium-services) sends requests to the Chrome Web Store through a server of its own to hide who asks. Gennium has no server, so it leaves this out.

## What changes in the code

| Part | Change |
| --- | --- |
| `src/shop.rs` (new) | Reads and checks the catalog, looks for a newer one, searches it, and knows the bad ones |
| `src/shop_page.rs` (new) | The page and the details of an entry |
| `src/crx.rs` | `fetch` and `refresh` take the source into account; the waiting time |
| `src/ext.rs`, `src/ui.rs` | The source of every installed extension |
| `src/intro.rs` | Password managers from the catalog |
| `extensions/` (new) | One file per extension |
| `tools/shop.py` (new) | Notes the version that was tried; checks the entries; builds, signs, and uploads the catalog |
| `.github/workflows/` | The checks for pull requests that touch `extensions/` |

A catalog that is damaged, too old, or not there leaves everything else as it is: installed extensions run, and the Chrome Web Store works as today.

On Linux the page appears once WebKitGTK [can run extensions](https://github.com/WebKit/WebKit/pull/75929). Until then the menu shows the present note.

## Steps

Each is a pull request of its own and useful without the next.

1. **Catalog and page.** Entries for uBlock Origin Lite, Bitwarden, 1Password, and Dashlane; search; the way to the Chrome Web Store with words, address, or id.
   Done when: a changed byte in the catalog, a smaller number, or a date in the past is refused in a test; the page opens without a network; and a search sends no request.
2. **Bad extensions and the waiting time.**
   Done when: an extension on the list is off after the next look at the catalog, also when it came from the Chrome Web Store; and a new version is held for three days in a test with a set clock.
3. **Hosted packages.** The workflow, the command for publishing, and a first extension by a contributor.
   Done when: the workflow turns down a package with a wrong key, a wrong SHA-256, or Manifest V2; and a hosted extension is installed and renewed on Windows and macOS.
4. **What it costs.** The memory each extension takes, measured like the browser itself, next to its entry.

## Fixed values

| | |
| --- | --- |
| Waiting time | Three days, and two weeks at most when more versions follow; the harmful version of 2024 was gone after 25 hours |
| A catalog is valid for | 90 days, so it is signed at least four times a year |
| Who merges entries | The maintainer |
| Name | "Store" on the page; the menu keeps "Extensions" |
