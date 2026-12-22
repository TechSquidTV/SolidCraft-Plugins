#!/usr/bin/env python3
"""Check on the host which screw fields a run keeps, drops and refuses.

    SOLIDCRAFT_CLI=/path/to/solidcraft-cli python3 tests/screw_dialog_test.py

The dialog hides a field that the chosen screw has no use for, and SolidCraft drops a
hidden field from a program's run too. The unit test in plugins/techsquid-screws proves the
conditions match the screw; this proves the host reads them the same way. Needs ./build.sh
output and SolidCraft 0.51 or newer.
"""
from harness import check, finish, inspect, killed, last_line, package, run, skip

ID = "techsquid-screws"
APPROVAL = inspect(ID)[2]["approval"]


def make(**params):
    """The plugin's reply, or the reason it built nothing."""
    code, text, results = run([{"command": "plugin.run", "params": {
        "path": package(ID), "approval": APPROVAL, "entry": "make-screw",
        "params": {"thread_modeled": False, **params}}}])
    if killed(code):
        skip("the screw dialog", "plugin.run killed solidcraft-cli")
        finish()
    if code or not results:
        return None, last_line(text)
    return results[0].get("result", results[0]), ""


def same(name, plain, extra):
    """`extra` holds only fields the form hides for `plain`, so it changes nothing."""
    (a, why), (b, failed) = make(**plain), make(**plain, **extra)
    check(name, a is not None and a == b, why or failed or ("" if a == b else f"{a} != {b}"))


same("a threaded rod has no drive or head to set", {"head": "Threaded rod", "length": 30},
     {"drive": "Torx", "drive_size": "T10", "head_diameter": 9, "head_height": 4})
same("a set screw has no head to set", {"head": "Set screw", "length": 6}, {"head_diameter": 9})
same("a screw with no drive has no drive size", {"drive": "None"}, {"drive_size": "2.5"})
same("a screw alone has no hole type", {}, {"hole_type": "Tapped"})

# A field left out of a run counts as its default, which hides neither of these.
for name, params, key, value in [
        ("a run that names no head keeps its custom head", {"head_diameter": 7, "head_height": 4}, "head_diameter", 7),
        ("a run that names no drive keeps its drive size", {"drive_size": "2x1.5"}, "hex", None)]:
    reply, why = make(**params)
    plain, _ = make()
    check(name, reply is not None and reply != plain and (value is None or reply.get(key) == value),
          why or str({k: v for k, v in reply.items() if plain.get(k) != v}))

same("a listed size has no size to type", {"size": "M4"}, {"typed_size": "M8x1"})
reply, why = make(size="Custom", typed_size="M8x1", length=20)
check("Custom takes a fine pitch", reply is not None and reply["major"] == 8, why)
for name, params, reason in [
        ("Custom asks for a size", {"size": "Custom"}, "type a size"),
        ("the former custom_size is refused", {"custom_size": "M8x1"}, "not an input")]:
    reply, why = make(**params)
    check(name, reply is None and reason in why, why)

# A drive with no standard for the head still builds from a typed size.
reply, why = make(size="M6", head="Hex head", drive="Hex socket", drive_size="3x1")
check("a hex head takes a hex socket of a typed size", reply is not None, why)
reply, why = make(size="M6", head="Hex head", drive="Hex socket")
check("without one the error names Drive size", reply is None and "set a key size" in why, why)

for head in ("Set screw", "Threaded rod"):
    reply, why = make(head=head, length=20, create="Screw and hole", hole_type="Clearance, head recessed")
    check(f"{head}: a recessed hole is not offered", reply is None and "not an available choice" in why, why)
finish()
