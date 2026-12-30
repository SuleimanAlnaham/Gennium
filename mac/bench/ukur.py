#!/usr/bin/env python3
"""Compare Gennium with other browsers: start, memory, processes, and work done while idle.

    python3 mac/bench/ukur.py [gennium] [helium] [brave] [--kosong] [--situs] [--lama] [--putaran=N]

Every browser is measured by itself with a new profile under target/bench, never with that of the user, and stays
behind the other windows. Gennium needs the build that a script can operate: mac/build.sh --uji.
Memory is the footprint that Activity Monitor shows, summed over all processes of a browser. It jumps for seconds while
a browser reads its lists of ads, so every number is the middle one of several samples, and the first run, in which the
lists are fetched, is not measured. With --putaran=N everything is done N times, each time with new profiles and with
another browser first, and the end shows the middle of the rounds.
"""
import ctypes, http.server, json, os, shutil, signal, sqlite3, statistics, subprocess, sys, threading, time

ROOT = os.path.realpath(os.path.join(os.path.dirname(__file__), "..", ".."))
WORK = os.path.join(ROOT, "target", "bench")
PORT = 8947
LOCAL = f"http://127.0.0.1:{PORT}/"
# The first one stays in front; the others open behind it.
SITES = ["https://www.youtube.com/", "https://id.wikipedia.org/wiki/Bandung", "https://github.com/torvalds/linux", "https://www.bbc.com/", "https://www.kompas.com/"]
CHROMIUM = ["--no-first-run", "--no-default-browser-check", "--use-mock-keychain", "--disable-backgrounding-occluded-windows", "--window-size=1200,780"]
APPS = {
    "gennium": os.path.join(ROOT, "dist/uji/Gennium.app"),
    "helium": "/Applications/Helium.app",
    "brave": "/Applications/Brave Browser.app",
}

lib = ctypes.CDLL("/usr/lib/libSystem.dylib")
base = (ctypes.c_uint32 * 2)()
lib.mach_timebase_info(base)


def usage(pid):
    """Footprint in bytes, processor time in seconds, and wakeups of one process."""
    b = (ctypes.c_uint64 * 40)()
    if lib.proc_pid_rusage(pid, 2, b) != 0:
        return None
    v = b[2:]  # after the id of the program
    return v[7], (v[0] + v[1]) * base[0] / base[1] / 1e9, v[2] + v[3]


def family(main):
    """The browser, its children, and the helpers macOS runs on its behalf (those of WebKit are not children)."""
    rows = [l.split() for l in subprocess.run(["ps", "-axo", "pid=,ppid="], capture_output=True, text=True).stdout.splitlines()]
    kids = {}
    for p, q in rows:
        kids.setdefault(int(q), []).append(int(p))
    out, todo = {main}, [main]
    while todo:
        for k in kids.get(todo.pop(), []):
            if k not in out:
                out.add(k)
                todo.append(k)
    out |= {int(p) for p, _ in rows if lib.responsibility_get_pid_responsible_for_pid(int(p)) == main}
    return out


def kinds(main, pids):
    """What each process is for, by its command line."""
    out = {}
    for l in subprocess.run(["ps", "-axo", "pid=,command="], capture_output=True, text=True).stdout.splitlines():
        pid, cmd = l.strip().split(" ", 1)
        if int(pid) in pids:
            page = "WebContent" in cmd or "--type=renderer" in cmd
            card = "WebKit.GPU" in cmd or "--type=gpu-process" in cmd
            out[int(pid)] = "aplikasi" if int(pid) == main else "halaman" if page else "grafis" if card else "jaringan dan lainnya"
    return out


def sample(main, secs=6):
    """Memory by kind of process, and the work done during `secs` seconds."""
    a = {p: usage(p) for p in family(main)}
    time.sleep(secs)
    b = {p: usage(p) for p in family(main)}
    mem, what = {}, kinds(main, b)
    for p, u in b.items():
        if u and p in what:
            mem[what[p]] = mem.get(what[p], 0) + u[0] / 1048576
    both = [(a[p], b[p]) for p in b if a.get(p) and b[p]]
    return {
        "mb": round(sum(mem.values())), "proses": len([u for u in b.values() if u]), "rinci": {k: round(v) for k, v in sorted(mem.items(), key=lambda x: -x[1])},
        "cpu_persen": round(sum(y[1] - x[1] for x, y in both) / secs * 100, 2), "bangun_per_dtk": round(sum(y[2] - x[2] for x, y in both) / secs),
    }


def steady(main, times=7):
    """The sample in the middle of several, by memory, with the smallest and the largest. About 30 seconds."""
    all_ = sorted((sample(main, 4) for _ in range(times)), key=lambda s: s["mb"])
    return all_[times // 2] | {"rentang_mb": [all_[0]["mb"], all_[-1]["mb"]]}


seen = {}


class Page(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path.startswith("/siap"):
            seen["siap"] = time.time()
        frames = b"<iframe src='/bingkai'></iframe>" * 20 if self.path.startswith("/banyak") else b""
        body = frames + b"<!doctype html><meta charset=utf-8><title>Ukur</title><h1>Ukur</h1><script>addEventListener('load',()=>fetch('/siap'))</script>"
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *a):
        pass


class Browser:
    def __init__(self, name, turn=1):
        self.name, self.app = name, APPS[name]
        # WebKit keeps the data of websites elsewhere, by the path of this folder: a new name is a new profile there too.
        self.dir = os.path.join(WORK, f"{name}-{int(time.time())}-{turn}")
        self.pipe = os.path.join(WORK, "perintah")
        shutil.rmtree(self.dir, ignore_errors=True)
        os.makedirs(self.dir)
        if name == "gennium":
            json.dump({"welcomed": True, "lang": 1, "restore": False}, open(os.path.join(self.dir, "pengaturan.json"), "w"))
            if not os.path.exists(self.pipe):
                os.mkfifo(self.pipe)
        else:
            # As after the welcome page of Helium, which is what lets it fetch its own blocker.
            os.makedirs(os.path.join(self.dir, "Default"))
            ready = {"helium": {"completed_onboarding": True, "services": {"enabled": True, "user_consented": True, "browser_updates": False}}}
            json.dump(ready if name == "helium" else {}, open(os.path.join(self.dir, "Default", "Preferences"), "w"))

    def start(self, urls):
        env, args = [], urls
        if self.name == "gennium":
            env = ["--env", f"GENNIUM_DATA={self.dir}", "--env", f"GENNIUM_UJI={self.pipe}"]
            args = urls[:1]
        else:
            args = CHROMIUM + [f"--user-data-dir={self.dir}"] + (urls or ["about:blank"])
        t = time.time()
        subprocess.run(["open", "-g", "-n", "-a", self.app, "--stderr", self.dir + ".log", *env, "--args", *args], check=True)
        self.pid = None
        while self.pid is None and time.time() - t < 15:
            for l in subprocess.run(["ps", "-axo", "pid=,command="], capture_output=True, text=True).stdout.splitlines():
                pid, cmd = l.strip().split(" ", 1)
                if cmd.startswith(self.app + "/Contents/MacOS/") and "--type=" not in cmd and (self.name == "gennium" or self.dir in cmd):
                    self.pid = int(pid)
        if self.name == "gennium":
            if urls[1:]:
                time.sleep(1)
                self.tell(*(f"buka {u}" for u in urls[1:]))
        return t

    def alive(self):
        return lib.proc_pidpath(self.pid, ctypes.create_string_buffer(4096), 4096) > 0

    def tell(self, *commands):
        """Commands for Gennium; see src/uji.rs. Never waits for a program that is gone."""
        for _ in range(100):
            try:
                f = os.open(self.pipe, os.O_WRONLY | os.O_NONBLOCK)
                break
            except OSError:
                if not self.alive():
                    raise SystemExit(f"{self.name} ended; see {self.dir}.log")
                time.sleep(0.02)
        os.write(f, "".join(c + "\n" for c in commands).encode())
        os.close(f)

    def missing(self):
        """Sites that never opened: a comparison without them would be worthless."""
        if self.name == "gennium":
            open_ = [v["url"] for v in json.load(open(os.path.join(self.dir, "riwayat.json")))]
        else:
            copy = os.path.join(WORK, "riwayat.sqlite")
            shutil.copy(os.path.join(self.dir, "Default", "History"), copy)
            open_ = [r[0] for r in sqlite3.connect(copy).execute("select url from urls where title != ''")]
            os.remove(copy)
        return [s for s in SITES if not any(u.startswith("/".join(s.split("/")[:3])) for u in open_)]

    def stop(self):
        os.kill(self.pid, signal.SIGTERM)
        for _ in range(50):
            if not self.alive():
                break
            time.sleep(0.1)
        time.sleep(0.7)


def serve():
    os.makedirs(WORK, exist_ok=True)
    s = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Page)
    threading.Thread(target=s.serve_forever, daemon=True).start()


def warm(all_):
    """The first run makes the profile and fetches lists; it is not measured, so the browsers do it side by side."""
    for b in all_:
        b.start([LOCAL])
    time.sleep(120)
    for b in all_:
        b.stop()


def empty(b):
    """Time until a small page has loaded, and the browser with nothing open for a minute and a half. About 2 minutes."""
    out, times = {}, []
    for _ in range(3):
        seen.clear()
        t = b.start([LOCAL])
        while "siap" not in seen and time.time() - t < 15:
            time.sleep(0.005)
        times.append(seen.get("siap", t + 15) - t)
        time.sleep(1.2)
        b.stop()
    out["buka_dtk"] = [round(x, 2) for x in times]
    out["buka_tengah"] = round(statistics.median(times), 2)
    b.start([])
    time.sleep(75)
    out["kosong"] = steady(b.pid)
    b.stop()
    return out


def busy(b):
    """The five sites after a minute, and with --lama also after 5 minutes. About 80 seconds, or 320."""
    out = {}
    t = b.start(SITES)
    for name, at in [("setelah_1_menit", 60)] + [("setelah_5_menit", 300)] * ("--lama" in sys.argv):
        time.sleep(max(0, t + at - 14 - time.time()))
        out[name] = steady(b.pid)
    b.stop()
    out["tidak_terbuka"] = b.missing()
    return out


def middle(rounds, *keys):
    """The middle of one number over all rounds, and all of them."""
    out = []
    for r in rounds:
        for k in keys:
            r = r.get(k) if r else None
        out.append(r)
    out = [x for x in out if x is not None]
    return out and [round(statistics.median(out), 2), out]


if __name__ == "__main__":
    serve()
    parts = [p for p, f in ((empty, "--kosong"), (busy, "--situs")) if f in sys.argv] or [empty, busy]
    names = [a for a in sys.argv[1:] if a in APPS] or list(APPS)
    turns = int(next((a.split("=")[1] for a in sys.argv if a.startswith("--putaran=")), 1))
    done = {n: [] for n in names}
    for turn in range(turns):
        order = names[turn % len(names):] + names[:turn % len(names)]
        all_ = [Browser(n, turn + 1) for n in order]
        warm(all_)
        for b in all_:
            r = {"putaran": turn + 1, "ukuran_mb": int(subprocess.run(["du", "-sm", b.app], capture_output=True, text=True).stdout.split()[0])}
            for p in parts:
                r |= p(b)
            done[b.name].append(r)
            json.dump(done, open(os.path.join(WORK, "hasil.json"), "w"), indent=1)
            print(b.name, json.dumps(r), flush=True)
            shutil.rmtree(b.dir, ignore_errors=True)
    for n in names:
        print(n, json.dumps({k[-1] if len(k) == 1 else k[0]: middle(done[n], *k) for k in (("buka_tengah",), ("kosong", "mb"), ("setelah_1_menit", "mb"), ("setelah_5_menit", "mb"))}))
