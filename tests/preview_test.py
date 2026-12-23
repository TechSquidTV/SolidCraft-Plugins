#!/usr/bin/env python3
"""Check that a live preview lists the thread that Run cuts.

    SOLIDCRAFT_CLI=/path/to/solidcraft-cli python3 tests/preview_test.py

The dialog runs an entry again each time a field settles, and cutting a thread takes most
of a run. `plugin.run` with `preview: true` is the run the dialog makes. Needs ./build.sh
output and SolidCraft 0.52 or newer.
"""
from harness import ROOT, check, finish, inspect, killed, last_line, package, run, skip

import json
import os

CASES = [
    ("techsquid-screws", "make-screw", {"size": "M3"}),
    ("techsquid-inserts", "make-insert", {"create": "Insert only"}),
    ("techsquid-nuts", "make-nut", {"size": "M5"}),
    ("techsquid-extrusions", "make-t-nut", {"size": "M5"}),
    ("techsquid-extrusions", "make-extrusion", {"size": "2020", "length": 60, "end_taps": "Start"}),
]


def threaded_entries():
    """Every entry with a Modeled thread field, so a new one can't be left out."""
    for plugin_id in sorted({c[0] for c in CASES} | set(os.listdir(os.path.join(ROOT, "plugins")))):
        manifest = os.path.join(ROOT, "plugins", plugin_id, "plugin.json")
        if os.path.isfile(manifest):
            with open(manifest) as f:
                for entry in json.load(f)["runtime"]["entries"]:
                    if "thread_modeled" in entry["input_schema"]["properties"]:
                        yield plugin_id, entry["name"]


def build(plugin_id, entry, params, preview):
    """The one body a run or a preview builds, or the reason it built none."""
    code, text, results = run([
        {"command": "plugin.run", "params": {
            "path": package(plugin_id), "approval": inspect(plugin_id)[2]["approval"],
            "entry": entry, "params": params, **({"preview": True} if preview else {})}},
        {"command": "inspect.measure"}])
    if killed(code):
        return None, "killed"
    if code or not results:
        return None, last_line(text)
    return results[1]["bodies"][0], ""


check("every entry with a Modeled thread has a case",
      sorted(threaded_entries()) == sorted(c[:2] for c in CASES), str(sorted(threaded_entries())))
for plugin_id, entry, params in CASES:
    name = f"{plugin_id} {entry}"
    (cut, why), (listed, _), (preview, failed) = (
        build(plugin_id, entry, params, False),
        build(plugin_id, entry, dict(params, thread_modeled=False), False),
        build(plugin_id, entry, params, True))
    if "killed" in (why, failed):
        skip(name, "plugin.run killed solidcraft-cli")
        continue
    if not (cut and listed and preview):
        check(name, False, why or failed)
        continue
    volumes = [b["volume_mm3"] for b in (cut, listed, preview)]
    check(f"{name}: Run cuts the thread and the preview lists it",
          volumes[1] - volumes[0] > 1 and abs(volumes[2] - volumes[1]) < 1e-6,
          "cut {:.2f}, listed {:.2f}, preview {:.2f} mm3".format(*volumes))

# A setting Run refuses is refused in the preview too, though the listed thread would fit.
too_many = {"size": "2080", "end_taps": "Both", "thread_modeled": True}
reasons = [build("techsquid-extrusions", "make-extrusion", too_many, p)[1] for p in (False, True)]
check("a preview refuses what Run refuses", "turn it off" in reasons[0] and reasons[0] == reasons[1], str(reasons))
finish()
