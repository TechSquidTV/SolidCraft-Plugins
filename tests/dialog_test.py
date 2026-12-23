#!/usr/bin/env python3
"""Check on the host that each dialog's conditions drop, keep and refuse what they should.

    SOLIDCRAFT_CLI=/path/to/solidcraft-cli python3 tests/dialog_test.py

The unit tests hold every form's conditions to its parser; this proves the host reads them
the same way. Screws has its own, screw_dialog_test.py. Needs ./build.sh output and
SolidCraft 0.52 or newer.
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
built("a rail with too many bores to cut lists its threads", RAILS, "make-extrusion",
      {"size": "2080", "end_taps": "Both", "length": 60}, lambda r: r["thread_modeled"] is False)
refused("a V-slot comes in no 4040", RAILS, "make-extrusion", {"slot": "V-slot", "size": "4040", "length": 60})
built("a T-slot does", RAILS, "make-extrusion", {"size": "4040", "length": 60})

same("a loose insert has no hole to set", INSERTS, "make-insert",
     {"create": "Insert only", "thread_modeled": False},
     {"hole_type": "Glue-in (stepped)", "hole_depth": "Through", "hole_adjust": 0.2})
built("a run that names no supplier keeps its custom length", INSERTS, "make-insert",
      {"create": "Insert only", "thread_modeled": False, "custom_length": 7}, lambda r: "7" in str(r))
refused("a size with no glue-in hole does not offer one", INSERTS, "make-insert",
        {"size": "M2 × 3", "hole_type": "Glue-in (stepped)"})

CLUTCH = {"type": "One-way clutch"}


same("a ball bearing has no keyways and no typed sizes", BEARINGS, "make-bearing",
     {"bore": "12"}, {"keyways": "Inner", "inner_keyway_width": 3, "custom_bore": 9})
same("a listed bore ignores the typed sizes", BEARINGS, "make-bearing",
     {**CLUTCH, "bore": "12"}, {"custom_bore": 9, "custom_diameter": 40, "custom_width": 20})
same("a typed bore has no outside diameter to choose", BEARINGS, "make-bearing",
     {**CLUTCH, "bore": "Custom"}, {"diameter": "80"})
same("a clutch with one keyway has no sizes for the other", BEARINGS, "make-bearing",
     {**CLUTCH, "bore": "12", "keyways": "Inner"},
     {"outer_keyway_depth": 1, "outer_keyway_width": 2, "outer_keyway_angle": 90})
same("the Part row is an answer, not a choice", BEARINGS, "make-bearing",
     {"bore": "10"}, {"result": "B6200ZZ", "result_width": "9 mm"})
same("a bore starts at its smallest outside diameter", BEARINGS, "make-bearing",
     {"bore": "10"}, {"diameter": "26"})
built("the 6 mm bore comes open", BEARINGS, "make-bearing", {"bore": "6", "closure": "Open"})
refused("the 8 mm bore does not", BEARINGS, "make-bearing", {"bore": "8", "closure": "Open"})
refused("a ball bearing has no 25 mm bore", BEARINGS, "make-bearing", {"bore": "25"})
refused("a clutch has no 6 mm bore", BEARINGS, "make-bearing", {**CLUTCH, "bore": "6"})
refused("a bore refuses another's outside diameter", BEARINGS, "make-bearing", {"bore": "17", "diameter": "47"})
refused("a 10 mm clutch does not come sealed", BEARINGS, "make-bearing",
        {**CLUTCH, "bore": "10", "closure": "Sealed"})
refused("a listed clutch has no outer keyway alone", BEARINGS, "make-bearing",
        {**CLUTCH, "bore": "12", "keyways": "Outer"})
built("a typed bore does", BEARINGS, "make-bearing", {**CLUTCH, "bore": "Custom", "keyways": "Outer"},
      lambda r: r["specification"]["outer_keyway"] and not r["specification"]["inner_keyway"])
for keyways, depth in (("Inner", 1.8), ("Inner and outer", 1.2)):
    built(f"a 12 mm clutch with keyways {keyways} starts at the listed depth", BEARINGS, "make-bearing",
          {**CLUTCH, "bore": "12", "keyways": keyways},
          lambda r: r["specification"]["inner_keyway"]["depth"] == depth)
built("a listed keyway can be resized", BEARINGS, "make-bearing",
      {**CLUTCH, "bore": "12", "keyways": "Inner", "inner_keyway_width": 3},
      lambda r: r["specification"]["inner_keyway"]["width"] == 3)
for entry, params in (("make-bearing", {"size": "608"}), ("make-bearing", {"find_by": "Dimensions", "match_bore": 8}),
                      ("make-csk", {"size": "CSK12P"})):
    reply, why = make(BEARINGS, entry, params)
    check(f"the former {entry} {params} is refused", reply is None and bool(why), why)
finish()
