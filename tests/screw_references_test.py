#!/usr/bin/env python3
"""Check screw seats and actual bodies through sketch, recess and placement edits."""
import json
import math
import os

from harness import ROOT, TMP, check, finish, inspect, killed, package, picks, run, skip
from headless import Headless


def cmd(command, **params):
    return {"command": command, "params": params}


def near(a, b):
    return abs(a - b) < 1e-4


def same(a, b):
    return all(near(x, y) for x, y in zip(a, b))


def rotate(point, yaw, tilt):
    a, t = math.radians(yaw), math.radians(tilt)
    x, y, z = point
    u, v = x * math.cos(a) - y * math.sin(a), x * math.sin(a) + y * math.cos(a)
    return [u, v * math.cos(t) - z * math.sin(t), v * math.sin(t) + z * math.cos(t)]


def test(kind, modeled=False, reuse=False, layout="plane", active_root=False):
    label = (f"{kind}, {'modeled' if modeled else 'cosmetic'}" + (", reused" if reuse else "")
             + (", layout first" if layout == "first" else ", on face" if layout == "face" else "")
             + (", root active" if active_root else ""))
    code, text, info = inspect("techsquid-screws")
    if code or not info:
        raise SystemExit(f"Build the packages first: {text}")
    saved = os.path.join(TMP, f"screws-{kind}-{modeled}-{reuse}-{layout}-{active_root}.json")
    recessed = kind in ("counterbore", "countersink")
    tapped = kind.startswith("tapped")
    sunk = kind in ("countersink", "tapped countersink")
    sink = 3.0 if kind == "counterbore" else 1.86 if sunk else 0.0
    # From the screw's origin to its seat: the cone's junction, or a tapped hole's surface.
    rim = 0.2 if kind == "countersink" else sink if tapped else 0.0
    yaw, tilt = (35, 25) if reuse and layout != "face" else (0, 0)
    params = {
        "size": "M3", "length": 8, "create": "Screw and hole",
        "hole_type": "Clearance, head recessed" if recessed else "Tapped" if tapped else "Clearance",
        "head": "Countersunk" if sunk else "Socket head",
        "thread_modeled": modeled,
    }
    setup = [
        cmd("parameters.change", name="thickness", expression="16 mm"),
        cmd("parameters.change", name="yaw", expression=f"{yaw} deg"),
        cmd("parameters.change", name="tilt", expression=f"{tilt} deg"),
        cmd("construct.plane.at_angle", base="XY", axis="Z", angle="yaw", name="Turned base"),
        cmd("construct.plane.at_angle", base="Turned base", axis="X", angle="tilt", name="Plate plane"),
    ]
    plate = [
        cmd("sketch.create", plane="Plate plane", name="Plate profile"),
        cmd("sketch.rectangle.two_point", p0=[-50, -50], p1=[50, 50]),
        cmd("sketch.finish"),
        cmd("solid.extrude", sketch="Plate profile", distance="thickness", body_name="Plate"),
    ]
    layout_steps = [
        cmd("construct.plane.offset", base="Plate plane", offset="thickness", name="Layout plane"),
        cmd("sketch.create", plane={"face": [0, 0, 16]} if layout == "face" else "Layout plane",
            name="Layout", project_edges=False),
        cmd("sketch.point", point=[15, 15], id="p"),
        cmd("sketch.circle.center", center=[-15, -15], radius=2, id="c"),
        cmd("sketch.finish"),
    ]
    setup += layout_steps + plate if layout == "first" else plate + layout_steps
    if reuse:
        setup.insert(0, cmd("component.create", name="Carrier", activate=True, grounded=True))
    if active_root:
        setup.append(cmd("component.activate", component=0))
    point, circle = picks("Layout", "p"), picks("Layout", "c", curve=True)
    for placement in (point, circle) if reuse else (point + circle,):
        setup.append(cmd("plugin.run", path=package("techsquid-screws"), approval=info["approval"],
                         entry="make-screw", params={**params, "placement": placement}))
    code, text, results = run(setup + [cmd("component.list")], save=saved)
    if killed(code):
        skip(label, "host killed while loading plugin")
        return
    check(label + ": build", code == 0, text[-1200:])
    if code:
        return
    if reuse:
        first, second = [r["component"] for r in results[-3:-1]]
        check(label + ": same definition reused", not first["reused"] and second["reused"]
              and first["component"] == second["component"])
    with open(saved) as f:
        doc = json.load(f)
    active = next(c["id"] for c in doc["components"] if c["name"] == "Carrier") if reuse and not active_root else 0
    check(label + ": active component restored", results[-1]["active"] == active)
    holes = [f["id"] for f in doc["features"] if f["type"] == "hole"]
    reads = [cmd("model.faces", body="Plate"), cmd("inspect.measure", summary=True), cmd("joint.inspect")]
    baseline = []

    def verify(stage, edits, xy, thickness, sinks, yaw=0, tilt=0, shift=(0, 0, 0)):
        code, text, results = run(edits + reads, inp=saved, save=saved)
        check(label + f": {stage} rebuild", code == 0, text[-1200:])
        if code:
            return
        faces, measure, joints = results[-3:]
        screws = [b for b in measure["bodies"] if b["name"] != "Plate"]
        seats = joints["joints"]
        check(label + f": {stage} healthy joints", len(seats) == 2
              and all(not j["errors"] and not j["conflicts"] for j in seats))
        check(label + f": {stage} closed bodies", len(screws) == 2 and all(b["closed"] for b in screws))
        normal = rotate([0, 0, 1], yaw, tilt)

        def world(point):
            return [v + d for v, d in zip(rotate(point, yaw, tilt), shift)]

        def on_axis(cylinder, center):
            delta = [a - b for a, b in zip(cylinder["origin"], center)]
            along = sum(a * b for a, b in zip(delta, normal))
            return same(delta, [along * v for v in normal])

        centers = [world([x, y, thickness - depth]) for (x, y), depth in zip(xy, sinks)]
        if not baseline:
            # Check axial and radial mass-center offsets independently of the
            # reported joint frame. The joint's fixed turn reference need not
            # follow sketch yaw, and a modeled helix is slightly asymmetric.
            for center in centers:
                b = min(screws, key=lambda b: math.dist(b["center_of_mass"], center))
                delta = [a - b for a, b in zip(b["center_of_mass"], center)]
                axial = sum(a * b for a, b in zip(delta, normal))
                radial = math.sqrt(max(0, sum(v * v for v in delta) - axial * axial))
                baseline.append((axial, radial, b["volume_mm3"]))
        for i, ((x, y), depth, center) in enumerate(zip(xy, sinks, centers)):
            target = world([x, y, thickness - depth + rim])
            matching = [j for j in seats if j["a"]["resolves"] and same(j["a"]["frame"]["origin"], target)]
            def referenced(snap):
                if tapped:
                    return snap["type"] == "axis" and bool(snap.get("axis"))
                return snap["type"] == "circle_center" and bool(snap.get("face")) and bool(snap.get("end"))
            check(label + f": {stage} seat {i + 1} follows hole", len(matching) == 1
                  and referenced(matching[0]["a"]["snap"])
                  and all(matching[0][side]["resolves"]
                          and same(matching[0][side]["frame"]["origin"], target)
                          and same(matching[0][side]["frame"]["z"], normal) for side in ("a", "b")))
            axial, radial, volume = baseline[i]
            def seated(body):
                delta = [a - b for a, b in zip(body["center_of_mass"], center)]
                along = sum(a * b for a, b in zip(delta, normal))
                across = math.sqrt(max(0, sum(v * v for v in delta) - along * along))
                return near(along, axial) and near(across, radial) and near(body["volume_mm3"], volume)
            check(label + f": {stage} screw {i + 1} actually moves", any(seated(b) for b in screws))
            check(label + f": {stage} bore {i + 1} follows", any(
                f.get("cylinder") and on_axis(f["cylinder"], center) for f in faces["faces"]))
            if kind == "counterbore":
                check(label + f": {stage} floor {i + 1} follows depth", any(
                    f.get("plane_normal") and same(f["plane_normal"], normal)
                    and same(f["centroid"], center) for f in faces["faces"]))

    xy, sinks = [(15, 15), (-15, -15)], [sink, sink]
    verify("initial", [], xy, 16, sinks, yaw, tilt)
    xy[0] = (25, 20)
    verify("move point", [cmd("sketch.edit", sketch="Layout"), cmd("sketch.move_point", point="p", to=xy[0]),
                          cmd("sketch.finish")], xy, 16, sinks, yaw, tilt)
    xy[1] = (-25, -20)
    verify("move circle", [cmd("sketch.edit", sketch="Layout"), cmd("sketch.move_point", point="c.center", to=xy[1]),
                           cmd("sketch.finish")], xy, 16, sinks, yaw, tilt)
    verify("raise plane", [cmd("parameters.change", name="thickness", expression="20 mm")], xy, 20, sinks, yaw, tilt)
    if recessed:
        key, original = ("hole.cb_depth", 3) if kind == "counterbore" else ("hole.cs_diameter", 6.72)
        # Increasing a 90-degree countersink's diameter by 2 deepens its seat by 1.
        scale = 1 if kind == "counterbore" else 2
        sinks = [sink + 1, sink if reuse else sink + 1]
        verify("edit recess", [cmd("parameters.change", name="recess", expression=f"{original + scale} mm"),
                               cmd("timeline.edit", feature=holes[0], set={key: "recess"})], xy, 20, sinks, yaw, tilt)
        sinks = [sink + 2, sink if reuse else sink + 2]
        verify("drive recess", [cmd("parameters.change", name="recess", expression=f"{original + 2 * scale} mm")],
               xy, 20, sinks, yaw, tilt)
    verify("rotate and tilt", [cmd("parameters.change", name="yaw", expression="90 deg"),
                               cmd("parameters.change", name="tilt", expression="60 deg")], xy, 20, sinks, 90, 60)
    verify("reopen", [], xy, 20, sinks, 90, 60)
    if reuse:
        verify("move carrier", [cmd("occurrence.move", occurrence="Carrier:1", translate=[100, 50, 20], move_grounded=True)],
               xy, 20, sinks, 90, 60, (100, 50, 20))
        verify("reopen moved carrier", [], xy, 20, sinks, 90, 60, (100, 50, 20))


def test_thin_countersunk_seat():
    """Filter by the cone/bore junction, even when the screw origin is below the plate."""
    with Headless() as host:
        host.command('solid.box', length=30, width=30, height=1.75,
                     corner=[-15, -15, 0], body_name='Plate')
        sketch = host.command('sketch.create', plane={'face': [0, 0, 1.75]}, name='Mount')['sketch']
        host.command('sketch.point', point=[0, 0], id='p')
        host.command('sketch.finish')
        approval = host.command('plugin.inspect', path=package('techsquid-screws'))['approval']
        result = host.command('plugin.run', path=package('techsquid-screws'), approval=approval,
                              entry='make-screw', allow_error=True, params={
                                  'size': 'M3', 'length': 8, 'create': 'Screw and hole',
                                  'hole_type': 'Clearance, head recessed', 'head': 'Countersunk',
                                  'thread_modeled': False, 'placement': picks(sketch, 'p')})
        check('thin countersunk seat builds', 'error' not in result, str(result))
        if 'error' in result:
            return
        check('thin countersunk fixture puts the screw origin below the plate', result['result']['at'][2] < 0)
        joints = host.command('joint.inspect')['joints']
        check('thin countersunk seat binds the junction inside the plate', len(joints) == 1
              and not joints[0]['errors'] and not joints[0]['conflicts']
              and all(same(joints[0][side]['frame']['origin'], [0, 0, 0.09]) for side in ['a', 'b']))


def test_low_countersunk_seat():
    """A head lower than 90 degrees seats where the 90 degree hole's cone ends, under the screw origin."""
    with Headless() as host:
        host.command('solid.box', length=30, width=30, height=20, corner=[-15, -15, 0], body_name='Plate')
        sketch = host.command('sketch.create', plane={'face': [0, 0, 20]}, name='Mount')['sketch']
        host.command('sketch.point', point=[0, 0], id='p')
        host.command('sketch.finish')
        approval = host.command('plugin.inspect', path=package('techsquid-screws'))['approval']
        result = host.command('plugin.run', path=package('techsquid-screws'), approval=approval,
                              entry='make-screw', allow_error=True, params={
                                  'size': 'M3', 'length': 8, 'create': 'Screw and hole', 'drive': 'None',
                                  'head': 'Countersunk', 'head_diameter': 7, 'head_height': 1.5,
                                  'thread_modeled': False, 'placement': picks(sketch, 'p')})
        check('low countersunk seat builds', 'error' not in result, str(result))
        if 'error' in result:
            return
        joints = host.command('joint.inspect')['joints']
        # A 7 mm mouth over a 3.4 mm bore is 1.8 mm deep.
        check('low countersunk seat binds the end of the cone', len(joints) == 1
              and not joints[0]['errors'] and not joints[0]['conflicts']
              and all(same(joints[0][side]['frame']['origin'], [0, 0, 18.2]) for side in ['a', 'b']))


def test_copied_tapped_seat_is_refused():
    """Do not turn the existing unsupported case into a joint on the wrong copy."""
    with Headless() as host:
        carrier = host.command('component.create', name='Carrier', activate=True, grounded=False)
        host.command('solid.box', length=40, width=40, height=12,
                     corner=[-20, -20, 0], body_name='Plate')
        sketch = host.command('sketch.create', plane={'face': [0, 0, 12]}, name='Mount')['sketch']
        host.command('sketch.point', point=[0, 0], id='p')
        host.command('sketch.finish')
        copied = host.command('occurrence.copy', component=carrier['component'],
                              parent=0, translate=[100, 0, 0])['occurrence']
        host.command('component.activate', component=carrier['component'], occurrence=copied, path=[copied])
        approval = host.command('plugin.inspect', path=package('techsquid-screws'))['approval']
        before = host.command('document.inspect', measure=False), host.command('component.list')
        result = host.command('plugin.run', path=package('techsquid-screws'), approval=approval,
                              entry='make-screw', allow_error=True, params={
                                  'size': 'M4', 'length': 8, 'create': 'Screw and hole',
                                  'hole_type': 'Tapped', 'thread_modeled': False,
                                  'placement': picks(sketch, 'p')})
        check('copied tapped seat refuses an unsupported axis placement',
              'complete hole and seating face' in result.get('error', ''), str(result))
        check('copied tapped seat failure preserves geometry and exact activation',
              (host.command('document.inspect', measure=False), host.command('component.list')) == before)


def test_gantry_track_direction():
    """The gantry's track section points +X into the extrusion at x = -100."""
    _, _, info = inspect("techsquid-screws")
    gantry = os.path.join(ROOT, "examples", "v-slot-gantry", "v-slot-gantry.json")
    boxes = {False: [-112, -95], True: [-105, -88]}
    for flip, (lo, hi) in boxes.items():
        label = f"gantry track, flip={flip}"
        code, text, results = run([
            cmd("plugin.run", path=package("techsquid-screws"), approval=info["approval"],
                entry="make-screw", params={"size": "M5", "length": 12, "thread_modeled": False,
                                            "flip": flip, "placement": picks("Track section", "track")}),
            cmd("inspect.measure", bodies=["Screw M5 x 12 socket"]),
        ], inp=gantry)
        if killed(code):
            skip(label, "host killed while loading plugin")
            continue
        check(label + ": build", code == 0, text[-1200:])
        if code:
            continue
        result, measure = results
        bounds = measure["bodies"][0]["bbox"]
        check(label + ": same anchor and expected head direction",
              same(result["at"], [-100, 0, 20]) and same(result["normal"], [-1 if flip else 1, 0, 0]))
        # A 5 mm head and 12 mm shank must trade sides of the same seating plane.
        check(label + ": actual screw spans head to tip",
              near(bounds["min"][0], lo) and near(bounds["max"][0], hi), str(bounds))


def test_bore_on_moved_plate():
    """A rigid screw follows the captured plate pose. Leave a pending pose to the user."""
    with Headless() as host:
        plate = host.command("component.create", name="Plate")["occurrence"]
        host.command("solid.box", length=40, width=30, height=20, body_name="Block")
        host.command("solid.hole", position=[20, 15, 20], diameter=6.4)
        host.command("component.activate", component="root")
        host.command("occurrence.move", occurrence=plate, capture=False, move_grounded=True,
                     to_matrix=[0, 0, 1, 100, 0, 1, 0, 0, -1, 0, 0, -100])
        wall = next(f for f in host.command("model.faces", body="Block")["faces"] if f.get("cylinder"))
        rim = next(e for e in host.command("model.edges", body="Block")["edges"]
                   if near(e["mid"][0], 120) and wall["name"] in e["name"].split("|"))
        pick = {"type": "edge", "body": "Block", "index": rim["index"], "point": rim["mid"]}
        approval = host.command("plugin.inspect", path=package("techsquid-screws"))["approval"]
        screw = dict(path=package("techsquid-screws"), approval=approval, entry="make-screw",
                     params={"size": "M5", "length": 12, "drive": "Torx", "thread_modeled": False,
                             "placement": [pick]})
        before = host.command("component.list"), host.command("inspect.measure", summary=True)
        rejected = host.command("plugin.run", allow_error=True, **screw)
        check("pending bore move asks for Capture Position",
              "Placement: use Capture Position" in rejected.get("error", ""), str(rejected))
        check("refused bore placement leaves the pending move, bodies and joints intact",
              before == (host.command("component.list"), host.command("inspect.measure", summary=True))
              and before[0]["pending_moves"] == [plate] and not host.command("joint.inspect")["joints"])
        host.command("component.capture_position")
        result = host.command("plugin.run", **screw)["result"]
        joint, = host.command("joint.inspect")["joints"]
        screw_body = next(b for b in host.command("inspect.measure", summary=True)["bodies"]
                          if b["name"] == result["component"]["component"])
        check("captured bore seats the Torx screw in the rotated world pose",
              same(screw_body["bbox"]["min"], [108, 10.75, -124.25])
              and same(screw_body["bbox"]["max"], [125, 19.25, -115.75])
              and joint["type"] == "rigid" and not joint["errors"] and not joint["conflicts"]
              and joint["a"]["occurrence"] == plate
              and all(joint[side]["resolves"] and same(joint[side]["frame"]["origin"], [120, 15, -120])
                      and same(joint[side]["frame"]["z"], [1, 0, 0]) for side in ["a", "b"]))


def test_gantry_bore_seats():
    """Seat the same custom screw at opposite ends, from a rim edge and a bore wall."""
    track = "V-slot 2020 x 200"
    gantry = os.path.join(ROOT, "examples", "v-slot-gantry", "v-slot-gantry.json")
    code, text, topology = run([cmd("model.faces", body=track), cmd("model.edges", body=track)], inp=gantry)
    check("gantry bore topology", code == 0, text[-1200:])
    if code:
        return
    wall = next(f for f in topology[0]["faces"] if near(f.get("cylinder", {}).get("radius", 0), 2.1))
    rim = next(e for e in topology[1]["edges"] if near(e["mid"][0], -100)
               and wall["name"] in e["name"].split("|"))
    _, _, info = inspect("techsquid-screws")
    steps = []
    for pick in [
        {"type": "edge", "body": track, "index": rim["index"], "point": rim["mid"]},
        {"type": "face", "body": track, "index": wall["index"], "point": [99, 2.1, 20]},
    ]:
        steps.append(cmd("plugin.run", path=package("techsquid-screws"), approval=info["approval"],
                         entry="make-screw", params={"size": "M5", "length": 12, "drive": "Torx",
                                                     "thread_modeled": False, "placement": [pick]}))
    saved = os.path.join(TMP, "gantry-with-custom-screws.json")
    code, text, results = run(steps, inp=gantry, save=saved)
    if killed(code):
        skip("gantry bore placement", "host killed while loading plugin")
        return
    check("gantry bore placement through the Screw picker", code == 0, text[-1200:])
    if code:
        return
    first, second = [r["component"] for r in results]
    check("gantry bore picks reuse the custom Torx definition", all(r["drive"] == "Torx" for r in results)
          and not first["reused"] and second["reused"] and first["component"] == second["component"]
          and first["occurrences"] != second["occurrences"])
    code, text, reads = run([cmd("inspect.measure", summary=True), cmd("joint.inspect")], inp=saved)
    check("gantry with seated screws reopens", code == 0, text[-1200:])
    if code:
        return
    name = first["component"]
    screws = [b for b in reads[0]["bodies"] if b["name"] == name or b["name"].startswith(name + " (")]
    joints = [j for j in reads[1]["joints"] if j["b"]["component_name"] == name]
    check("two gantry screws and two rigid seats", len(screws) == len(joints) == 2)
    for sign, result in zip((-1, 1), results):
        x = sign * 100
        at = [x, 0, 20]
        normal = [sign, 0, 0]
        # The socket head projects 5 mm outside the rail and the shank reaches 12 mm inside.
        lo, hi = sorted((x + sign * 5, x - sign * 12))
        check(f"gantry screw at X={x} spans the bore and the exposed head",
              any(b["closed"] and same(b["bbox"]["min"], [lo, -4.25, 15.75])
                  and same(b["bbox"]["max"], [hi, 4.25, 24.25]) for b in screws))
        check(f"gantry joint at X={x} binds the screw to the bore end",
              any(j["type"] == "rigid" and not j["errors"] and not j["conflicts"]
                  and j["b"]["occurrence"] in result["component"]["occurrences"]
                  and j["a"]["component_name"] == track and j["a"]["snap"].get("face") == wall["name"]
                  and j["a"]["snap"].get("end") and j["a"]["resolves"] and j["b"]["resolves"]
                  and same(j["a"]["frame"]["origin"], at) and same(j["a"]["frame"]["z"], normal)
                  and same(j["b"]["frame"]["origin"], at) for j in joints))


if __name__ == "__main__":
    test_gantry_track_direction()
    test_gantry_bore_seats()
    test_bore_on_moved_plate()
    test_thin_countersunk_seat()
    test_low_countersunk_seat()
    test_copied_tapped_seat_is_refused()
    for kind in ("clearance", "counterbore", "countersink", "tapped"):
        test(kind)
    test("counterbore", modeled=True, reuse=True)
    test("countersink", modeled=True)
    test("tapped", modeled=True)
    test("tapped countersink")
    test("tapped countersink", modeled=True, reuse=True)
    test("tapped", modeled=True, reuse=True)
    test("tapped", layout="first")
    test("tapped", modeled=True, reuse=True, layout="first", active_root=True)
    test("tapped", modeled=True, reuse=True, layout="face", active_root=True)
    finish()
