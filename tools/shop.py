#!/usr/bin/env python3
"""The catalog of extensions: one file per extension in extensions/, and one per harmful extension in extensions/bad/,
signed as a whole. See docs/extension-store.md.

    python3 tools/shop.py check              every entry is complete and well formed
    python3 tools/shop.py tried ID [SYSTEM=yes|part|no ...]
                                             note the version the Chrome Web Store has now: its SHA-256, its permissions, and
                                             today; and how it did on a system
    python3 tools/shop.py build              a new catalog, signed, in assets/shop/; it goes into the next Gennium
    python3 tools/shop.py publish            the same catalog into the release `extensions` on GitHub

Signing needs the key in the Keychain of the one who publishes; `KEY` in src/shop.rs is its public half.
"""
import base64, datetime, hashlib, io, json, os, re, struct, subprocess, sys, tempfile, urllib.request, zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ENTRIES, OUT = os.path.join(ROOT, "extensions"), os.path.join(ROOT, "assets", "shop")
REPO, RELEASE = "mubaroqadb/Gennium", "extensions"
DAYS = 90
LANGUAGES = "en id es zh ar vi ru ja ko fr de th pt it pl cs nl ms he hi zh-TW tr hu".split()
STORE = "https://clients2.google.com/service/update2/crx?response=redirect&os=mac&arch=arm64&os_arch=arm64&prod=chromiumcrx&prodchannel=&prodversion=150.0.0.0&lang=en&acceptformat=crx3&x=id%3D{}%26uc"
FIELDS = {"name": str, "by": str, "about": dict, "from": str, "source": str, "works": dict, "tried": dict, "may": list}
MORE = {"kind": str, "note": dict}
BAD = {"name": str, "why": dict, "source": str}


def entries(folder=ENTRIES):
    return {f[:-5]: json.load(open(os.path.join(folder, f), encoding="utf-8")) for f in sorted(os.listdir(folder)) if f.endswith(".json")} if os.path.isdir(folder) else {}


def harmful():
    return entries(os.path.join(ENTRIES, "bad"))


def texts(e, *fields):
    for f in fields:
        text = e.get(f, {})
        if text and "en" not in text:
            yield f"`{f}` has no English text"
        for l, t in text.items():
            if l not in LANGUAGES or not isinstance(t, str) or not 0 < len(t) <= 140 or "\n" in t:
                yield f"`{f}` in {l}: one line of up to 140 letters, in a language of Gennium"


def wrong_bad(i, e):
    """What is wrong with an entry in extensions/bad/."""
    if not re.fullmatch("[a-p]{32}", i):
        yield "the file is not named after the id of the extension"
    if e.keys() != BAD.keys() or any(not isinstance(e[f], kind) or not e[f] for f, kind in BAD.items()):
        yield "it needs `name`, `why`, and `source`, and nothing else"
        return
    yield from texts(e, "why")
    if not e["source"].startswith("https://"):
        yield "`source` is not the https address of a report"
    if i in entries():
        yield "it is in the store as well"


def wrong(i, e):
    """What is wrong with an entry, one sentence each."""
    if not re.fullmatch("[a-p]{32}", i):
        yield "the file is not named after the id of the extension"
    for f, kind in FIELDS.items():
        if not isinstance(e.get(f), kind) or not e[f] and f not in ("works", "may"):
            yield f"`{f}` is missing"
            return
    for f in e.keys() - FIELDS.keys() - MORE.keys():
        yield f"`{f}` is unknown"
    if len(e["name"]) > 60 or len(e["by"]) > 60:
        yield "the name or the author is longer than 60 letters"
    yield from texts(e, "about", "note")
    if e["from"] != "chrome":
        yield "`from` can only be `chrome` so far"
    if not e["source"].startswith("https://"):
        yield "`source` is not an https address"
    if any(s not in ("windows", "macos", "linux") or w not in ("yes", "part", "no") for s, w in e["works"].items()):
        yield "`works` names a system (windows, macos, linux) and yes, part, or no; a system without an entry was not tried"
    if "part" in e["works"].values() and not e.get("note"):
        yield "`note` has to say what does not work"
    t = e["tried"]
    if t.keys() != {"version", "sha256", "date"} or not re.fullmatch("[0-9a-f]{64}", t["sha256"]) or not re.fullmatch(r"\d{4}-\d\d-\d\d", t["date"]):
        yield "`tried` needs the version, the SHA-256 of the package, and the date"


def check():
    bad = [f"{i}: {w}" for i, e in entries().items() for w in wrong(i, e)] + [f"bad/{i}: {w}" for i, e in harmful().items() for w in wrong_bad(i, e)]
    print("\n".join(bad) or f"{len(entries())} entries are fine, and {len(harmful())} harmful ones")
    return not bad


def wants(m):
    """The permissions, collected like `read` in src/crx.rs."""
    return sorted({*m.get("permissions", []), *m.get("host_permissions", []), *(p for c in m.get("content_scripts", []) for p in c.get("matches", []))})


def tried(i, works):
    raw = urllib.request.urlopen(STORE.format(i), timeout=60).read()
    m = json.loads(zipfile.ZipFile(io.BytesIO(raw[12 + struct.unpack("<I", raw[8:12])[0]:])).read("manifest.json").decode("utf-8-sig"))
    f = os.path.join(ENTRIES, i + ".json")
    e = json.load(open(f, encoding="utf-8"))
    e["tried"] = {"version": m["version"], "sha256": hashlib.sha256(raw).hexdigest(), "date": str(datetime.date.today())}
    e["may"] = wants(m)
    e.setdefault("works", {}).update(w.split("=") for w in works)
    json.dump(e, open(f, "w", encoding="utf-8"), ensure_ascii=False, indent=2)
    open(f, "a").write("\n")
    print(e["name"], m["version"], e["works"], len(e["may"]), "permissions")


def sign(text):
    key = base64.b64decode(subprocess.run(["security", "find-generic-password", "-s", "gennium-catalog-key", "-w"], capture_output=True, text=True, check=True).stdout.strip())
    with tempfile.NamedTemporaryFile() as f:
        os.chmod(f.name, 0o600)
        f.write(key)
        f.flush()
        s = subprocess.run(["openssl", "dgst", "-sha256", "-keyform", "DER", "-sign", f.name], input=text.encode(), capture_output=True, check=True).stdout
        f.seek(0)
        f.write(b"\0" * len(key))
    return base64.b64encode(s).decode()


def build():
    if not check():
        return False
    name, seal = os.path.join(OUT, "catalog.json"), os.path.join(OUT, "catalog.sig")
    number = json.load(open(name))["number"] + 1 if os.path.exists(name) else 1
    today = datetime.date.today()
    c = {"number": number, "made": str(today), "until": str(today + datetime.timedelta(DAYS)), "list": sorted(({"id": i, **e} for i, e in entries().items()), key=lambda e: e["name"].lower()), "bad": [{"id": i, **e} for i, e in harmful().items()]}
    raw = json.dumps(c, ensure_ascii=False, separators=(",", ":")).encode()
    os.makedirs(OUT, exist_ok=True)
    open(name, "wb").write(raw)
    open(seal, "w").write(f"{number} {sign(f'Gennium catalog {number} {hashlib.sha256(raw).hexdigest()}')}\n")
    print(f"catalog {number}: {len(c['list'])} extensions, {len(c['bad'])} harmful ones, {len(raw)} bytes, until {c['until']}")
    return True


def publish():
    """The signature goes last. It names the number, and with it the file, so nobody ever gets half of an old catalog."""
    gh = lambda *a: subprocess.run(["gh", *a, "--repo", REPO], check=True, capture_output=True, text=True).stdout
    number = json.load(open(os.path.join(OUT, "catalog.json")))["number"]
    with tempfile.TemporaryDirectory() as d:
        new = os.path.join(d, f"catalog-{number}.json")
        open(new, "wb").write(open(os.path.join(OUT, "catalog.json"), "rb").read())
        gh("release", "upload", RELEASE, new)
        gh("release", "upload", RELEASE, os.path.join(OUT, "catalog.sig"), "--clobber")
    print("published", number)
    return True


if __name__ == "__main__":
    a = sys.argv[1:]
    done = {"check": check, "build": build, "publish": publish}.get(a[0]) if len(a) == 1 else None
    if done:
        sys.exit(0 if done() else 1)
    if len(a) > 1 and a[0] == "tried":
        tried(a[1], a[2:])
    else:
        sys.exit(__doc__)
