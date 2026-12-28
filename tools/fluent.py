#!/usr/bin/env python3
"""Writes the icons of the edition for Linux to linux/icons.txt: python3 tools/fluent.py

Windows has the font "Segoe Fluent Icons", which stays with Windows. Microsoft gives the same drawings away as "Fluent UI
System Icons" (MIT). This takes the outlines of those Gennium uses, and writes one per line: the number the icon has in the
font, and its path on a grid of 20 by 20, with only M, L, C, and Z in it.
"""
import math, re, sys, urllib.parse, urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

FROM = "https://raw.githubusercontent.com/microsoft/fluentui-system-icons/main/assets/"
ICONS = """E700 navigation|E706 weather_sunny|E707 location|E708 weather_moon|E70F edit|E710 add|E711 dismiss|E712 more_horizontal|E713 settings
E714 filmstrip|E716 people|E718 pin|E719 shopping_bag|E71B link|E720 mic|E721 search|E722 camera|E727 incognito|E72A arrow_right|E72B arrow_left
E72C arrow_clockwise|E72E lock_closed|E733 prohibited|E734 star|E735 star:filled|E736 book_open|E737 window|E738 subtract|E73E checkmark
E740 arrow_maximize|E749 print|E74D delete|E74E save|E74F speaker_off|E765 keyboard|E767 speaker_2|E768 play|E769 pause|E76B chevron_left
E76C chevron_right|E76E emoji|E771 paint_brush|E774 globe|E77A pin_off|E77B person|E77F clipboard_paste|E790 color|E7A6 arrow_redo
E7A7 arrow_undo|E7BA warning|E7C4 tab_desktop_multiple|E7E8 power|E7F8 laptop|E80F home|E81C history|E823 clock|E896 arrow_download
E8A3 zoom_in|E8A4 library|E8A7 window_multiple|E8AC rename|E8B3 select_all_on|E8B7 folder|E8B9 image|E8BB dismiss|E8C6 cut|E8C8 copy
E8D6 music_note_2|E8D7 key|E8DE folder_open|E8E5 document|E8F4 folder_add|E8FD text_bullet_list|E90C panel_left|E90D panel_right|E916 timer
E91B image_multiple|E921 subtract|E922 maximize|E923 square_multiple|E943 code|E946 info|E950 developer_board|EA18 shield|EA3B circle:filled|EA86 puzzle_piece
EA8F alert|EC4A top_speed|EFFF leaf_one|F2B7 translate"""


def fetch(name):
    name, _, style = name.partition(":")
    folder = " ".join(w.capitalize() for w in name.split("_"))
    url = f"{FROM}{urllib.parse.quote(folder)}/SVG/ic_fluent_{name}_20_{style or 'regular'}.svg"
    try:
        return urllib.request.urlopen(url, timeout=30).read().decode()
    except urllib.error.HTTPError as e:
        sys.exit(f"{url}: {e}")


def arc(x0, y0, rx, ry, turn, large, sweep, x, y):
    """An arc of SVG as curves; see the notes on implementation in its standard."""
    if rx == 0 or ry == 0 or (x0, y0) == (x, y):
        return [(x0, y0, x, y, x, y)]
    f, rx, ry = math.radians(turn), abs(rx), abs(ry)
    c, s = math.cos(f), math.sin(f)
    a, b = c * (x0 - x) / 2 + s * (y0 - y) / 2, -s * (x0 - x) / 2 + c * (y0 - y) / 2
    k = (a / rx) ** 2 + (b / ry) ** 2
    if k > 1:
        rx, ry = rx * math.sqrt(k), ry * math.sqrt(k)
    q = max(0.0, ((rx * ry) ** 2 - (rx * b) ** 2 - (ry * a) ** 2) / ((rx * b) ** 2 + (ry * a) ** 2))
    q = math.sqrt(q) * (-1 if large == sweep else 1)
    u, v = q * rx * b / ry, -q * ry * a / rx
    mx, my = c * u - s * v + (x0 + x) / 2, s * u + c * v + (y0 + y) / 2
    t0 = math.atan2((b - v) / ry, (a - u) / rx)
    d = math.atan2((-b - v) / ry, (-a - u) / rx) - t0
    d += 2 * math.pi * ((sweep and d < 0) - (not sweep and d > 0))
    n = max(1, math.ceil(abs(d) / (math.pi / 2) - 1e-9))
    h, out = 4 / 3 * math.tan(d / n / 4), []
    at = lambda p, r: (mx + c * rx * p - s * ry * r, my + s * rx * p + c * ry * r)
    for i in range(n):
        p, r = t0 + d * i / n, t0 + d * (i + 1) / n
        out.append(at(math.cos(p) - h * math.sin(p), math.sin(p) + h * math.cos(p)) + at(math.cos(r) + h * math.sin(r), math.sin(r) - h * math.cos(r)) + at(math.cos(r), math.sin(r)))
    return out


def plain(d):
    out, x, y, sx, sy, old = [], 0.0, 0.0, 0.0, 0.0, None
    put = lambda c, *v: out.append(c + " ".join(f"{round(n, 2):g}" for n in v))
    for c, rest in re.findall(r"([MmLlHhVvCcSsQqTtAaZz])([^MmLlHhVvCcSsQqTtAaZz]*)", d):
        up, far = c.upper(), c.isupper()
        if up == "Z":
            put("Z")
            x, y, old = sx, sy, None
            continue
        if up == "A":  # the two flags may stand right next to the number that follows
            num = r"\s*,?\s*([-+]?(?:\d+\.?\d*|\.\d+)(?:e[-+]?\d+)?)"
            v = [float(n) for m in re.findall(num * 3 + r"\s*,?\s*([01])\s*,?\s*([01])" + num * 2, rest) for n in m]
        else:
            v = [float(n) for n in re.findall(r"[-+]?(?:\d+\.?\d*|\.\d+)(?:e[-+]?\d+)?", rest)]
        size = {"M": 2, "L": 2, "H": 1, "V": 1, "C": 6, "S": 4, "Q": 4, "T": 2, "A": 7}[up]
        for i in range(0, len(v), size):
            p, bx, by = v[i : i + size], 0 if far else x, 0 if far else y
            if up in "HV":
                x, y = (p[0] + bx, y) if up == "H" else (x, p[0] + by)
                put("L", x, y)
                old = None
                continue
            if up == "A":
                ex, ey = p[5] + bx, p[6] + by
                for k in arc(x, y, p[0], p[1], p[2], bool(p[3]), bool(p[4]), ex, ey):
                    put("C", *k)
                x, y, old = ex, ey, None
                continue
            q = [n + (bx if j % 2 == 0 else by) for j, n in enumerate(p)]
            if up == "M" and i == 0:
                sx, sy = q
                put("M", *q)
            elif up in "ML":
                put("L", *q)
            elif up == "C":
                put("C", *q)
            elif up == "S":
                f = (2 * x - old[0], 2 * y - old[1]) if old else (x, y)
                put("C", *f, *q)
            else:
                f = q[:2] if up == "Q" else ((2 * x - old[0], 2 * y - old[1]) if old else (x, y))
                e = q[-2:]
                put("C", x + 2 / 3 * (f[0] - x), y + 2 / 3 * (f[1] - y), e[0] + 2 / 3 * (f[0] - e[0]), e[1] + 2 / 3 * (f[1] - e[1]), *e)
                old, (x, y) = f, e
                continue
            old = (q[-4], q[-3]) if up in "CS" else None
            x, y = q[-2:]
    return "".join(out)


def main():
    all = [i.split(" ") for i in ICONS.replace("\n", "|").split("|")]
    with ThreadPoolExecutor(8) as pool:
        files = list(pool.map(fetch, [n for _, n in all]))
    lines = ["# Fluent UI System Icons, Copyright (c) 2020 Microsoft Corporation, MIT license. Made by tools/fluent.py."]
    for (code, name), svg in zip(all, files):
        paths = re.findall(r'<path[^>]*? d="([^"]+)"', svg)
        assert paths and 'viewBox="0 0 20 20"' in svg, name
        lines.append(f"{code}|{plain(''.join(paths))}")
    to = Path(__file__).parent.parent / "linux" / "icons.txt"
    to.write_text("\n".join(lines) + "\n")
    print(f"{len(all)} icons, {to.stat().st_size // 1024} KB")


main()
