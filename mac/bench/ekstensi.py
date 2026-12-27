#!/usr/bin/env python3
"""Do extensions of the Chrome Web Store run in Gennium? For those the welcome offers, and before new ones are added.

    python3 mac/bench/ekstensi.py [ID ...]

Downloads them from the store into target/bench, puts them into an empty profile, and shows whether their background
runs, the errors WebKit reports, and what their button opens. Needs the build that a script can operate:
mac/build.sh --uji. The package goes through no check here, unlike in Gennium itself.
"""
import io, json, os, shutil, struct, sys, time, urllib.request, zipfile
import ukur as u

OFFERED = {"nngceckbapebfimnlniiiahkandclblb": "Bitwarden", "aeblfdkhhhdcdjpifhhbdiojplfjncoa": "1Password", "fdjamakpfbbddfjaooikfcpapjohcfmg": "Dashlane"}
STORE = "https://clients2.google.com/service/update2/crx?response=redirect&os=mac&arch=arm64&os_arch=arm64&prod=chromiumcrx&prodchannel=&prodversion=150.0.0.0&lang=en&acceptformat=crx3&x=id%3D{}%26uc"
READ = "js document.title='isi: '+document.body.innerText.replace(/\\s+/g,' ').trim().slice(0,150)"


def package(i):
    f = os.path.join(u.WORK, "toko", i + ".crx")
    if not os.path.exists(f):
        os.makedirs(os.path.dirname(f), exist_ok=True)
        open(f, "wb").write(urllib.request.urlopen(STORE.format(i), timeout=60).read())
    raw = open(f, "rb").read()
    return zipfile.ZipFile(io.BytesIO(raw[12 + struct.unpack("<I", raw[8:12])[0]:]))


def main(ids):
    b, popup = u.Browser("gennium"), {}
    log = b.dir + ".log"
    if os.path.exists(log):
        os.remove(log)
    json.dump({"welcomed": True, "lang": 1, "restore": True, "mem_limit": 0}, open(b.dir + "/pengaturan.json", "w"))
    json.dump(["ublock-origin-lite.crx"], open(b.dir + "/bawaan.json", "w"))
    for i in ids:
        d = f"{b.dir}/ekstensi/{i}"
        package(i).extractall(d)
        shutil.rmtree(d + "/_metadata", ignore_errors=True)
        popup[i] = json.load(open(d + "/manifest.json", encoding="utf-8-sig")).get("action", {}).get("default_popup")
    json.dump([{"id": i, "on": True, "gone": False, "pin": True, "stale": False} for i in ids], open(b.dir + "/ekstensi.json", "w"))
    b.start([u.LOCAL])
    time.sleep(11)
    b.tell("ekstensi")
    time.sleep(3)
    for i in ids:
        if popup[i]:
            b.tell("tab 0", f"buka chrome-extension://{i}/{popup[i]}")
            time.sleep(0.8)
    time.sleep(6)
    for n in range(len(ids)):
        b.tell(f"tab {n + 1}")
        time.sleep(1)
        b.tell(READ)
        time.sleep(0.4)
    b.tell("keluar")
    time.sleep(2)
    if b.alive():
        b.stop()
    print("\n".join(l[:600] for l in open(log).read().splitlines() if l.startswith(("ekstensi", "latar"))))
    for t in json.load(open(b.dir + "/sesi.json"))["tabs"][1:]:
        print("tombol", t["url"][19:51], "|", t["title"])


if __name__ == "__main__":
    u.serve()
    main(sys.argv[1:] or list(OFFERED))
