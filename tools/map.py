#!/usr/bin/env python3
"""Makes crates/core/src/map.bin, the outlines behind the weather map: map.py <folder with the files> <map.bin>

The files are the GeoJSON ones of Natural Earth (public domain), from
https://github.com/nvkelso/natural-earth-vector/tree/master/geojson

Land, lakes, borders of countries, borders of states: a number of shapes, each a number of points, each point the
difference to the one before in 1/STEP degrees. Then the places, the most important first: longitude, latitude, name. All numbers are varints.
"""
import json, sys
from pathlib import Path

STEP = 500
# How far a line may stray from the original, in degrees.
LOOSE = 0.004


def simpler(p):
    """Douglas-Peucker, without recursion."""
    if len(p) < 3:
        return p
    keep, todo = {0, len(p) - 1}, [(0, len(p) - 1)]
    if p[0] == p[-1]:
        far = max(range(len(p)), key=lambda i: (p[i][0] - p[0][0]) ** 2 + (p[i][1] - p[0][1]) ** 2)
        keep.add(far)
        todo = [(0, far), (far, len(p) - 1)]
    while todo:
        a, b = todo.pop()
        (x0, y0), (x1, y1) = p[a], p[b]
        dx, dy = x1 - x0, y1 - y0
        n = dx * dx + dy * dy
        worst, at = LOOSE * LOOSE, None
        for i in range(a + 1, b):
            x, y = p[i][0] - x0, p[i][1] - y0
            t = 0 if n == 0 else min(1, max(0, (x * dx + y * dy) / n))
            d = (x - t * dx) ** 2 + (y - t * dy) ** 2
            if d > worst:
                worst, at = d, i
        if at is not None:
            keep.add(at)
            todo += [(a, at), (at, b)]
    return [p[i] for i in sorted(keep)]


def varint(n):
    n = n * 2 if n >= 0 else -n * 2 - 1
    out = bytearray()
    while n > 127:
        out.append(n & 127 | 128)
        n >>= 7
    out.append(n)
    return bytes(out)


def shapes(path, least, want=lambda p: True):
    lines = []
    for f in json.loads(path.read_text())["features"]:
        g = f["geometry"]
        if not g or not want(f["properties"]):
            continue
        c = g["coordinates"]
        lines += {"Polygon": lambda: c, "MultiPolygon": lambda: [r for p in c for r in p], "LineString": lambda: [c], "MultiLineString": lambda: c}[g["type"]]()
    out, n, points = bytearray(), 0, 0
    for l in lines:
        q = []
        for x, y, *_ in simpler([tuple(p[:2]) for p in l]):
            v = (round(x * STEP), round(y * STEP))
            if not q or q[-1] != v:
                q.append(v)
        if len(q) < least:
            continue
        out += varint(len(q))
        x = y = 0
        for a, b in q:
            out += varint(a - x) + varint(b - y)
            x, y = a, b
        n, points = n + 1, points + len(q)
    print(path.name, n, "shapes", points, "points", len(out), "bytes")
    return varint(n) + out


def places(path):
    rows = []
    for f in json.loads(path.read_text())["features"]:
        p = f["properties"]
        rows.append((p["scalerank"], -(p["pop_max"] or 0), p["name"], *f["geometry"]["coordinates"][:2]))
    rows.sort()
    out = bytearray(varint(len(rows)))
    for _, _, name, x, y in rows:
        name = name.encode()
        out += varint(round(x * STEP)) + varint(round(y * STEP)) + varint(len(name)) + name
    print(path.name, len(rows), "places", len(out), "bytes")
    return out


src, to = map(Path, sys.argv[1:])
data = shapes(src / "ne_10m_land.geojson", 4) + shapes(src / "ne_10m_lakes.geojson", 4)
data += shapes(src / "ne_10m_admin_0_boundary_lines_land.geojson", 2) + shapes(
    # Not where every small town is a district of its own.
    src / "ne_10m_admin_1_states_provinces_lines.geojson", 2, lambda p: p["MIN_ZOOM"] <= 8
)
data += places(src / "ne_10m_populated_places_simple.geojson")
to.write_bytes(data)
print(len(data), "bytes")
