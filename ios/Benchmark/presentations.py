"""Read app presentations and hitches from a single iPhone Instruments recording."""
import math
import subprocess
import sys
import xml.etree.ElementTree as ET


def rows(xml):
    root = ET.fromstring(xml)
    columns = [c.text for c in root.findall("./node/schema/col/mnemonic")]
    if not columns:
        raise ValueError("Missing Instruments table. Check the recording template and Xcode version.")
    # xctrace reuses earlier values, sometimes nested inside another column.
    refs = {e.get("id"): e for e in root.iter() if e.get("id")}
    for row in root.findall("./node/row"):
        cells = [refs[e.get("ref")] if e.get("ref") else e for e in row]
        yield {key: cell.text or cell.get("fmt") for key, cell in zip(columns, cells)}


def table(path, name):
    query = f'/trace-toc/run[@number="1"]/data/table[@schema="{name}"]'
    return list(rows(subprocess.check_output(
        ["xcrun", "xctrace", "export", "--input", path, "--xpath", query])))


def measure(app, start, end, updates, swaps, hitches):
    # Several updates can feed one displayed surface. Count the swap once.
    ids = {u["swap-id"] for u in updates if u["process"] == app and u["swap-id"] is not None}
    times = sorted({int(s["timestamp"]) for s in swaps
                    if s["swap-id"] in ids and start <= int(s["timestamp"]) < end})
    durations = [int(h["duration"]) / 1e6 for h in hitches
                 if h["process"] == app and start <= int(h["start"]) < end]
    return times, durations


def report(path):
    phases = [p for p in table(path, "OSSignpostIntervals")
              if p["subsystem"] == "local.zoom" and p["name"] == "Alderhaven"]
    expected = [f"{view} playing={n}" for view in ("close", "full", "zoom") for n in (0, 1)]
    if [p["start-message"] for p in phases] != expected:
        raise ValueError("Expected six complete Alderhaven signposts")
    updates = table(path, "hitches-updates")
    swaps = table(path, "display-surface-swap")
    hitches = table(path, "hitches")
    for phase in phases:
        start = int(phase["start"])
        label = phase["start-message"]
        times, durations = measure(phase["process"], start, start + int(phase["duration"]),
                                   updates, swaps, hitches)
        if len(times) < 2 and (label.startswith("zoom") or label.endswith("=1")):
            raise ValueError(f"No presentation intervals for {label}. Check the Display track.")
        print(label, len(times), "presentations,", len(durations), "hitches, total/max ms",
              f"{sum(durations):.2f}/{max(durations, default=0):.2f}")
        gaps = sorted((b - a) / 1e6 for a, b in zip(times, times[1:]))
        if gaps:
            ms = [gaps[math.ceil(len(gaps) * p / 100) - 1] for p in (50, 95, 99, 100)]
            over = [sum(t > 1000 / hz for t in gaps) for hz in (120, 60, 30, 20)]
            print(f"  first after {(times[0] - start) / 1e6:.2f} ms, {len(gaps)} gaps,",
                  "p50/95/99/max", "/".join(f"{t:.2f}" for t in ms),
                  "over 8.33/16.67/33.33/50 ms", "/".join(map(str, over)))


if __name__ == "__main__":
    report(sys.argv[1])
