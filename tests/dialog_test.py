#!/usr/bin/env python3
"""Check on the host that each dialog's conditions drop, keep and refuse what they should.

    SOLIDCRAFT_CLI=/path/to/solidcraft-cli python3 tests/dialog_test.py

The unit tests hold every form's conditions to its parser; this proves the host reads them
the same way. Screws has its own, screw_dialog_test.py. Needs ./build.sh output and
SolidCraft 0.51 or newer.
"""
from harness import check, finish, inspect, killed, last_line, package, run, skip

BEARINGS, INSERTS, NUTS, RAILS = (f"techsquid-{name}" for name in
                                  ("bearings", "inserts", "nuts", "extrusions"))
APPROVALS = {plugin: inspect(plugin)[2]["approval"] for plugin in (BEARINGS, INSERTS, NUTS, RAILS)}


def make(plugin, entry, params):
    """The plugin's reply, or the reason it built nothing."""
    code, text, results = run([{"command": "plugin.run", "params": {
        "path": package(plugin), "approval": APPROVALS[plugin], "entry": entry, "params": params}}])
    if killed(code):
        skip("the dialogs", "plugin.run killed solidcraft-cli")
        finish()
    if code or not results:
        return None, last_line(text)
    return results[0].get("result", results[0]), ""


def same(name, plugin, entry, plain, extra):
    """`extra` holds only fields the form hides for `plain`, so it changes nothing."""
    (a, why), (b, failed) = make(plugin, entry, plain), make(plugin, entry, {**plain, **extra})
    check(name, a is not None and a == b, why or failed or ("" if a == b else f"{a} != {b}"))


def refused(name, plugin, entry, params):
    reply, why = make(plugin, entry, params)
    check(name, reply is None and "not an available choice" in why, why)


def built(name, plugin, entry, params, ok=lambda reply: True):
    reply, why = make(plugin, entry, params)
    check(name, reply is not None and ok(reply), why or str(reply)[:300])


same("a nut alone has no pocket to adjust", NUTS, "make-nut",
     {"thread_modeled": False}, {"pocket_adjust": 0.5})
refused("a lock nut comes in no M2", NUTS, "make-nut", {"style": "Nylon-insert lock nut", "size": "M2"})
built("a plain nut does", NUTS, "make-nut", {"size": "M2", "thread_modeled": False})

same("a listed nut size has no size to type", NUTS, "make-nut",
     {"size": "M4", "thread_modeled": False}, {"typed_size": "M8x1"})
built("Custom takes a fine pitch", NUTS, "make-nut",
      {"size": "Custom", "typed_size": "M8x1", "thread_modeled": False}, lambda r: r["major"] == 8)

same("a fixed-length rail measures its holes from the start", RAILS, "make-extrusion",
     {"length": 100, "screw_holes": True, "hole_positions": "30"}, {"holes_from": "End"})
same("a rail with no screw holes has none to place", RAILS, "make-extrusion",
     {"length": 100}, {"hole_positions": "30", "hole_face": "+X"})
built("Screw holes shows where to drill them", RAILS, "make-extrusion",
      {"length": 100, "screw_holes": True, "hole_positions": "30", "hole_face": "+X"},
      lambda r: r["holes"] == [{"face": "+X", "at": 30.0}])
reply, why = make(RAILS, "make-extrusion", {"length": 100, "holes": "30"})
check("the former holes field is refused", reply is None and "not an input" in why, why)
same("a rail with plain ends has no thread", RAILS, "make-extrusion",
     {"length": 100}, {"thread_modeled": False})
refused("a V-slot comes in no 4040", RAILS, "make-extrusion", {"slot": "V-slot", "size": "4040", "length": 60})
built("a T-slot does", RAILS, "make-extrusion", {"size": "4040", "length": 60})

same("a loose insert has no hole to set", INSERTS, "make-insert",
     {"create": "Insert only", "thread_modeled": False},
     {"hole_type": "Glue-in (stepped)", "hole_depth": "Through", "hole_adjust": 0.2})
built("a run that names no supplier keeps its custom length", INSERTS, "make-insert",
      {"create": "Insert only", "thread_modeled": False, "custom_length": 7}, lambda r: "7" in str(r))
refused("a size with no glue-in hole does not offer one", INSERTS, "make-insert",
        {"size": "M2 × 3", "hole_type": "Glue-in (stepped)"})

same("a bearing found by size has no dimensions to match", BEARINGS, "make-bearing",
     {"find_by": "Size"}, {"match_bore": 17})
same("a bearing found by dimensions has no size", BEARINGS, "make-bearing",
     {"find_by": "Dimensions", "match_width": 7}, {"size": "625"})
same("a run that doesn't say how finds a bearing by size", BEARINGS, "make-bearing",
     {"size": "625"}, {"match_width": 7})
built("a 626 found by dimensions comes open", BEARINGS, "make-bearing",
      {"find_by": "Dimensions", "match_bore": 6, "closure": "Open"})
same("a search ignores the sizes of a clutch from scratch", BEARINGS, "make-csk",
     {"start_from": "Dimensions", "match_bore": 15, "match_width": 11, "narrow_by_outer_keyway": "Enabled"},
     {"size": "CSK8", "custom_bore": 9, "closure": "Lip seals", "inner_keyway_width": 3})
same("a clutch from scratch has no preset", BEARINGS, "make-csk",
     {"start_from": "From scratch", "custom_bore": 13, "custom_diameter": 34, "custom_width": 12},
     {"size": "CSK15", "match_bore": 15, "inner_keyway_width": 3})
built("a 626 comes open", BEARINGS, "make-bearing", {"size": "626", "closure": "Open"})
refused("a 608 does not", BEARINGS, "make-bearing", {"size": "608", "closure": "Open"})
same("a preset with no outer keyway has no sizes for one", BEARINGS, "make-csk",
     {"size": "CSK12P"}, {"outer_keyway_depth": 1, "outer_keyway_width": 2, "outer_keyway_angle": 90})
KEYED = {"size": "CSK12PP"}
plain, _ = make(BEARINGS, "make-csk", KEYED)
built("None removes a keyway whose sizes were filled", BEARINGS, "make-csk",
      {**KEYED, "inner_keyway": "None", "inner_keyway_width": 4, "inner_keyway_depth": 1.5},
      lambda r: r["specification"]["inner_keyway"] is None and plain["specification"]["inner_keyway"])
built("a preset's keyway can be resized", BEARINGS, "make-csk", {**KEYED, "inner_keyway_width": 3},
      lambda r: r["specification"]["inner_keyway"]["width"] == 3)
built("a run that names no preset keeps its keyway width", BEARINGS, "make-csk", {"inner_keyway_width": 3},
      lambda r: r["specification"]["inner_keyway"]["width"] == 3)
finish()
