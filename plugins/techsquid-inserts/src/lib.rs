//! Heat-set insert generator for SolidCraft.
//!
//! One entry, `make-insert`. Every selected sketch point or circle gets the hole for the
//! insert, drilled into the part under it, and a placement of the insert component. The face end
//! sits on the point and the tip runs into the part. With nothing selected, an insert
//! alone sits on the origin. The outside is CNC Kitchen's: two knurled rings that twist
//! opposite ways, a groove between them, and a smooth pilot at the tip (see `knurl`).
//! `solid.hole` bores that body and threads it. A JLC3DP insert takes its hole and its
//! outside from `jlc`.

pub mod catalog;
pub mod hints;
pub mod insert;
pub mod jlc;
pub mod knurl;
pub mod provider;

use fasteners::seat::{dot, near, Faces};
use fasteners::FOLDER;
use insert::{HoleCut, HoleShape, Params};
use plugin_kit::component::{self as fasten, Definition, Placed, Site};
use plugin_kit::host::{add_new, body_name_of, cut_bodies, sketch_id};
use plugin_kit::name;
use plugin_kit::place::{self, opposite, Placement, Spot};
use plugin_kit::Runner;
use serde_json::{json, Value};

/// Drill the holes, then build the inserts. Returns a summary of what was made.
pub fn make_insert<R: Runner>(r: &mut R, p: &Params) -> Result<Value, String> {
    let spots = place::resolve_all(r, &p.place)?;
    if spots.is_empty() {
        // Hole and insert, the default, still makes the insert in an empty design. Only
        // a run that would make nothing but a hole is refused.
        let skipped = insert::CREATE.nothing_selected(p.create)?;
        let places = [Placement::on_origin()];
        let (placed, report) = place_inserts(r, p, &places)?;
        let mut reply = summary(p, &places, &[], skipped, Some(&placed));
        reply["library"] = report;
        return Ok(reply);
    }
    // The holes go first: the insert would otherwise be a body under the point too.
    let mut drilled: Vec<String> = Vec::new();
    if let Some(cut) = &p.cut {
        for (sketch, _) in place::by_sketch(&spots) {
            add_new(&mut drilled, cut_holes(r, p, cut, sketch, &spots)?);
        }
    }
    let mut places: Vec<Placement> = spots.iter().map(|spot| spot.place).collect();
    let (placed, report) = if p.create.part() {
        if let Some(cut) = &p.cut {
            follow_holes(r, cut, &drilled, &mut places)?;
        }
        // The reply keeps the picked points; a seated flange puts the insert below them.
        let seats: Vec<Placement> = places
            .iter()
            .map(|place| Placement {
                point: place.tip(seat_depth(p)),
                ..*place
            })
            .collect();
        let (placed, report) = place_inserts(r, p, &seats)?;
        (Some(placed), report)
    } else {
        (None, Value::Null)
    };
    let mut reply = summary(p, &places, &drilled, false, placed.as_ref());
    reply["library"] = report;
    Ok(reply)
}

/// Turns each place to face the way its hole went. The host drills into the material,
/// whichever side of the sketch that is, and a sketch under the part has it above.
fn follow_holes<R: Runner>(
    r: &mut R,
    cut: &HoleCut,
    drilled: &[String],
    places: &mut [Placement],
) -> Result<(), String> {
    let radius = match cut.shape {
        HoleShape::Straight { diameter } | HoleShape::Counterbored { diameter, .. } => diameter,
        HoleShape::Stepped { d2, .. } => d2,
    } / 2.0;
    let parts = Faces::read_all(r, drilled, places, true)?;
    for place in places {
        // How far the hole's wall is above the sketch, in the nearest of the parts.
        let above = parts
            .iter()
            .filter_map(|(_, faces)| faces.nearest_wall(place, |c| near(c.radius, radius)))
            .map(|wall| {
                let to = std::array::from_fn(|i| wall.centroid[i] - place.point[i]);
                dot(to, place.normal)
            })
            .min_by(|a, b| a.abs().total_cmp(&b.abs()));
        if above.is_some_and(|above| above > 1e-5) {
            place.normal = opposite(place.normal);
            place.y_dir = opposite(place.y_dir);
        }
    }
    Ok(())
}

/// The plugin id, which an insert component's metadata names.
pub const PLUGIN: &str = "techsquid-inserts";

/// One insert component, built once and placed on every point.
fn place_inserts<R: Runner>(
    r: &mut R,
    p: &Params,
    places: &[Placement],
) -> Result<(Placed, Value), String> {
    let base = body_base(p);
    let representation = provider::representation(p);
    let custom = representation.product.kind == parts::ProductKind::Custom;
    let description = description(p, custom);
    let def = Definition {
        plugin: PLUGIN,
        base: &base,
        description: &description,
        bom_type: if custom { "normal" } else { "purchased" },
        // `#2-56` has no tap name here, so its bore is plain and has no thread to cut.
        site: Site::for_thread(p.modeled && p.plain_bore.is_none()),
    };
    let number = provider::part_number(p)?;
    let creation = fasten::creation_calls(def.site, |mut r, site, name| {
        build_insert(&mut r, p, site, name)
    })?;
    fasten::insert(
        r,
        creation,
        places,
        FOLDER,
        |library| {
            library.ensure_built(&def, &number, &representation, |mut r, site, name| {
                build_insert(&mut r, p, site, name)
            })
        },
        |_, _| Ok(()),
    )
}

/// The parts list's line. An insert with its own sizes gives those, not the row it
/// started from, so two of them don't read the same.
fn description(p: &Params, custom: bool) -> String {
    let maker = match (custom, p.jlc) {
        (true, _) => "Custom",
        (false, Some(_)) => insert::JLC3DP,
        (false, None) => insert::CNC_KITCHEN,
    };
    if p.custom {
        let size = name::sized(&p.thread, p.length);
        let wide = fasteners::metric::number(p.diameter);
        return format!("{maker} heat-set insert {size}, {wide} mm wide");
    }
    format!("{maker} heat-set insert {}", p.size)
}

/// How far below the picked point the insert's open face sits.
fn seat_depth(p: &Params) -> f64 {
    p.jlc.map_or(0.0, |insert| insert.seat_depth())
}

/// The body name before any number: `Insert M3 x 5.7`. The thread and the length are
/// the ones built, so a custom thread or length shows in the name. JLC3DP's say
/// `JLC` before the size: a CNC Kitchen insert can have the same thread and length, and
/// a name that continued its name would count as one of its bodies.
pub fn body_base(p: &Params) -> String {
    let size = name::sized(&p.thread, p.length);
    match p.jlc {
        Some(_) => format!("Insert JLC {size}"),
        None => format!("Insert {size}"),
    }
}

/// The hole feature's name: its kind and the insert it is for, `Heat-set hole M3 x 5.7`.
/// With Hole only there is no insert body, so this is the only place the size shows.
/// A JLC3DP hole carries the type's own name, which the order's drawing has to give.
pub fn hole_name(p: &Params, cut: &HoleCut, feature: &str) -> String {
    if let Some(insert) = p.jlc {
        return format!("{} {feature} {}", insert::JLC3DP, insert.part);
    }
    let kind = match cut.shape {
        HoleShape::Straight { .. } | HoleShape::Counterbored { .. } => "Heat-set",
        HoleShape::Stepped { .. } => "Glue-in",
    };
    format!("{kind} {feature} {}", name::sized(&p.thread, p.length))
}

/// One hole feature for every point of `sketch`, so the holes follow the sketch. No
/// target is named: the host drills the body under each point. Returns those bodies.
fn cut_holes<R: Runner>(
    r: &mut R,
    p: &Params,
    cut: &HoleCut,
    sketch: &str,
    spots: &[Spot],
) -> Result<Vec<String>, String> {
    let points: Vec<&str> = spots
        .iter()
        .filter(|spot| spot.sketch == sketch)
        .map(|spot| spot.point.as_str())
        .collect();
    let mut hole = json!({"sketch": sketch, "points": points, "name": hole_name(p, cut, "hole")});
    let mut pilot = None;
    match cut.shape {
        HoleShape::Straight { diameter } => {
            hole["diameter"] = json!(diameter);
            if let Some(depth) = cut.depth {
                hole["depth"] = json!(depth);
            }
        }
        // The host measures `depth` from the surface, past the counterbore.
        HoleShape::Counterbored { diameter, step } => {
            hole["type"] = json!("counterbore");
            hole["cb_diameter"] = json!(step.diameter);
            hole["cb_depth"] = json!(step.depth);
            hole["diameter"] = json!(diameter);
            hole["depth"] = json!(cut.depth);
        }
        HoleShape::Stepped { d1, d2, d3, l1, l2 } => {
            hole["type"] = json!("counterbore");
            hole["cb_diameter"] = json!(d1);
            hole["cb_depth"] = json!(l1);
            hole["diameter"] = json!(d2);
            hole["depth"] = json!(l2);
            // The host starts a hole at the surface under the point, which is now the
            // floor of the step at `l2`. The pilot's depth is what is left below it.
            let mut below = json!({
                "sketch": sketch,
                "points": points,
                "diameter": d3,
                "name": hole_name(p, cut, "pilot"),
            });
            if let Some(depth) = cut.depth {
                below["depth"] = json!(depth - l2);
            }
            pilot = Some(below);
        }
    }
    let through = cut.depth.is_none();
    let mut bodies = drilled(&r.run("solid.hole", hole)?, through && pilot.is_none())?;
    if let Some(pilot) = pilot {
        add_new(&mut bodies, drilled(&r.run("solid.hole", pilot)?, through)?);
    }
    Ok(bodies)
}

/// The bodies a hole changed. A through hole on a sketch that is not on a face of the
/// part also drills whatever lies beyond it, and that is refused.
fn drilled(reply: &Value, through: bool) -> Result<Vec<String>, String> {
    let bodies = cut_bodies(reply, "to drill", "Insert only")?;
    if through && bodies.len() > 1 {
        return Err(format!(
            "hole_depth: a through hole here drills {} bodies ({}); use Blind, or put the sketch on a face of the part",
            bodies.len(),
            bodies.join(", ")
        ));
    }
    Ok(bodies)
}

/// One insert body, named `body_name`, with its face end on `place`.
fn build_insert<R: Runner>(
    r: &mut R,
    p: &Params,
    place: &Placement,
    body_name: &str,
) -> Result<(), String> {
    // The insert is made on the origin and moved to `place` before its bore is tapped:
    // see [`plugin_kit::component`].
    let site = place;
    let place = &Placement {
        point: [0.0, 0.0, 0.0],
        ..*site
    };
    // Every feature and sketch of this insert starts with its name.
    let named = |feature: &str| name::part(body_name, feature);
    if let Some(insert) = p.jlc {
        let shape = insert.shape();
        let body = core(r, place, &shape.core, body_name)?;
        for (i, knurl) in shape.knurls.iter().enumerate() {
            let label = match shape.knurls.len() {
                1 => "Knurl".to_string(),
                _ => format!("Knurl {}", i + 1),
            };
            sweep(
                r,
                place,
                &body,
                Band {
                    from_face: knurl.from_face,
                    length: knurl.length,
                    section: insert.teeth(knurl),
                    twist_deg: knurl.twist_deg,
                    operation: "join",
                },
                &named(&label),
            )?;
        }
        bore(r, p, place, site, &body, body_name)?;
        if let Some(slot) = shape.slot {
            // Past the tip and the crests, so no face of the cut lies on the insert's.
            let (x, y) = (slot.width / 2.0, p.diameter);
            sweep(
                r,
                site,
                &body,
                Band {
                    from_face: slot.from_face,
                    length: p.length - slot.from_face + 1.0,
                    section: vec![[-x, -y], [x, -y], [x, y], [-x, y]],
                    twist_deg: 0.0,
                    operation: "cut",
                },
                &named("Slot"),
            )?;
        }
        return Ok(());
    }
    let shape = knurl::shape(p.length, p.diameter, p.major, p.press_hole);
    // The core, the groove, the neck and the pilot are one revolved section.
    let body = core(r, place, &shape.core_profile(), body_name)?;
    sweep(
        r,
        place,
        &body,
        Band {
            from_face: 0.0,
            length: shape.upper,
            section: knurl::star(knurl::TEETH, shape.crest, shape.root),
            twist_deg: shape.upper_twist,
            operation: "join",
        },
        &named("Upper knurl"),
    )?;
    sweep(
        r,
        place,
        &body,
        Band {
            from_face: shape.middle_start,
            length: shape.middle,
            section: knurl::star(knurl::TEETH, shape.middle_crest, shape.root),
            twist_deg: shape.middle_twist,
            operation: "join",
        },
        &named("Middle knurl"),
    )?;
    revolve(
        r,
        place,
        &shape.chamfer_cut(),
        json!({
            "operation": "cut",
            "targets": [body],
            "name": named("Middle chamfer"),
        }),
    )?;
    bore(r, p, place, site, &body, body_name)
}

/// The revolved body every insert starts from. Returns the name the host gave it.
fn core<R: Runner>(
    r: &mut R,
    place: &Placement,
    section: &[[f64; 2]],
    body_name: &str,
) -> Result<String, String> {
    let made = revolve(
        r,
        place,
        section,
        json!({
            "operation": "new",
            "name": name::part(body_name, "Core"),
            "body_name": body_name,
        }),
    )?;
    body_name_of(&made).ok_or_else(|| "the insert body was not named".to_string())
}

/// Moves the insert from `place`, where it was built, to its `site` and threads it there.
fn bore<R: Runner>(
    r: &mut R,
    p: &Params,
    place: &Placement,
    site: &Placement,
    body: &str,
    body_name: &str,
) -> Result<(), String> {
    let named = |feature: &str| name::part(body_name, feature);
    if site.point != place.point {
        r.run(
            "solid.move",
            json!({"bodies": [body], "translate": site.point, "name": named("Move to site")}),
        )?;
    }
    let place = site;
    let mut hole = json!({
        "position": place.point,
        "direction": opposite(place.normal),
        "depth": p.length,
        "targets": [body],
        "name": named("Bore"),
    });
    // `#2-56` has no tap name in this host, so the bore is a plain diameter.
    if let Some(diameter) = p.plain_bore {
        hole["diameter"] = json!(diameter);
        hole["modeled"] = json!(false);
    } else {
        hole["thread"] = json!(p.thread);
        hole["modeled"] = json!(p.modeled);
    }
    r.run("solid.hole", hole)?;
    Ok(())
}

/// Revolves `section` about the insert's axis. The section is in a sketch through the
/// axis: x is the radius along `x_dir` and y the depth from the face toward the tip.
/// `feature` holds the operation, the name and any target; the sketch takes the name.
fn revolve<R: Runner>(
    r: &mut R,
    place: &Placement,
    section: &[[f64; 2]],
    feature: Value,
) -> Result<Value, String> {
    let name = feature["name"].as_str().unwrap_or("Insert").to_string();
    plugin_kit::revolve::build(
        r,
        &Placement {
            normal: opposite(place.normal),
            ..*place
        },
        &format!("{name} section"),
        plugin_kit::revolve::Section::Solid(section),
        feature,
    )
}

/// A section swept along the insert's axis: one band of the knurl, or a slot.
struct Band {
    /// Where it starts, measured from the face toward the tip.
    from_face: f64,
    length: f64,
    section: Vec<[f64; 2]>,
    twist_deg: f64,
    operation: &'static str,
}

fn sweep<R: Runner>(
    r: &mut R,
    place: &Placement,
    body: &str,
    band: Band,
    name: &str,
) -> Result<(), String> {
    let origin = place.tip(band.from_face);
    let profile = r.run(
        "sketch.create",
        json!({
            "name": format!("{name} profile"),
            "plane": {
                "origin": origin,
                "x_dir": place.x_dir,
                "y_dir": place.y_dir,
            },
        }),
    )?;
    let profile_id = sketch_id(&profile)?;
    r.run(
        "sketch.line",
        json!({
            "sketch": profile_id,
            "closed": true,
            "points": band.section,
        }),
    )?;
    r.run("sketch.finish", json!({}))?;
    let path = r.run(
        "sketch.create",
        json!({
            "name": format!("{name} path"),
            "plane": {
                "origin": origin,
                "x_dir": place.x_dir,
                "y_dir": opposite(place.normal),
            },
        }),
    )?;
    let path_id = sketch_id(&path)?;
    let drawn = r.run(
        "sketch.line",
        json!({
            "sketch": path_id,
            "points": [[0.0, 0.0], [0.0, band.length]],
        }),
    )?;
    let curve = created_curve(&drawn)?;
    r.run("sketch.finish", json!({}))?;
    r.run(
        "solid.sweep",
        json!({
            "sketch": profile_id,
            "path_sketch": path_id,
            "path": [curve],
            "twist": band.twist_deg,
            "operation": band.operation,
            "targets": [body],
            "name": name,
        }),
    )?;
    // A sweep leaves both sketches shown, where an extrude or a revolve hides its own.
    // The path starts on the insert's axis at its open face, the very point a screw is
    // placed on, and a screw placed on a point of the path would take the path's
    // sketch normal, square to the axis, and lie on its side. Hidden, neither can be picked.
    // Hiding is cosmetic, so a host that refuses it still keeps the insert.
    let _ = r.run(
        "browser.visibility",
        json!({"visible": false, "items": [profile_id, path_id]}),
    );
    Ok(())
}

fn created_curve(reply: &Value) -> Result<String, String> {
    reply
        .get("created")
        .and_then(|created| created.get("curves"))
        .and_then(Value::as_array)
        .and_then(|curves| curves.first())
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| "sketch.line did not return a curve id".to_string())
}

/// `skipped` is true when a hole was asked for and nothing was selected to drill.
fn summary(
    p: &Params,
    places: &[Placement],
    drilled: &[String],
    skipped: bool,
    placed: Option<&Placed>,
) -> Value {
    let hole = p.cut.filter(|_| !skipped).map(|cut| match cut.shape {
        HoleShape::Straight { diameter } => json!({
            "type": insert::STRAIGHT,
            "diameter": diameter,
            "depth": cut.depth,
        }),
        HoleShape::Counterbored { diameter, step } => json!({
            "type": "Heat-set (counterbored)",
            "diameter": diameter,
            "cb_diameter": step.diameter,
            "cb_depth": step.depth,
            "depth": cut.depth,
        }),
        HoleShape::Stepped { d1, d2, d3, l1, l2 } => json!({
            "type": insert::STEPPED,
            "d1": d1, "d2": d2, "d3": d3, "l1": l1, "l2": l2,
            "depth": cut.depth,
        }),
    });
    let reply = json!({
        "create": insert::CREATE.label(p.create),
        "supplier": if p.jlc.is_some() { insert::JLC3DP } else { insert::CNC_KITCHEN },
        "hole": hole,
        "drilled": drilled,
        "size": p.size,
        "thread": p.thread,
        "length": p.length,
        "diameter": p.diameter,
        "modeled": p.modeled,
        "blind_depth": p.jlc.map_or(p.length + 1.0, |insert| insert.total_depth()),
        "plastic_hole": p.hole,
        "min_wall": p.wall,
        "seat_depth": seat_depth(p),
        "note": note(p, skipped),
    });
    fasten::with_placements(reply, places, placed)
}

/// What was left out of the run, then what a JLC3DP order still needs. The host drops
/// the fields the dialog hides before the plugin sees them, so a program that sets one
/// is told here that it has no effect.
fn note(p: &Params, skipped: bool) -> Option<String> {
    let skipped = skipped.then(|| insert::CREATE.skipped());
    if p.jlc.is_none() {
        return skipped;
    }
    let order = format!(
        "JLC3DP installs these inserts and sets their size and hole, so any hole_type, hole_depth, hole_adjust, custom_diameter, custom_length or custom_thread in this run was ignored. Keep {} mm of plastic around each hole, and a flat {} x {} mm area at it where you can. Export only the printed part, and give {} at each hole on the drawing you upload with the order.",
        jlc::WALL,
        jlc::FLAT,
        jlc::FLAT,
        p.size
    );
    Some(match skipped {
        Some(skipped) => format!("{skipped}. {order}"),
        None => order,
    })
}

/// The line the app shows when a run starts.
pub fn describe(p: &Params) -> String {
    let what = insert::CREATE.label(p.create);
    match (p.jlc, p.cut) {
        (None, _) => format!("{what}: {} insert, {} mm", p.thread, p.length),
        (Some(insert), None) => format!("{what}: JLC3DP {}", insert.part),
        (Some(insert), Some(_)) => format!(
            "{what}: JLC3DP {}, hole {} mm wide and {} mm deep; keep {} mm of plastic around it",
            insert.part,
            insert.hole,
            insert.total_depth(),
            jlc::WALL
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Rec {
        calls: Vec<(String, Value)>,
        sketch: i64,
    }
    impl Runner for Rec {
        fn site(&mut self, _: [f64; 2]) -> plugin_kit::Placement {
            plugin_kit::Placement::on_origin()
        }

        fn run(&mut self, command: &str, args: Value) -> Result<Value, String> {
            // Placing the fastener is checked on its own; these check the build.
            if let Some(reply) = plugin_kit::component::stand_in(command) {
                return Ok(reply);
            }
            let reply = match command {
                "sketch.create" => {
                    self.sketch += 1;
                    json!({"sketch": self.sketch})
                }
                "sketch.line" => json!({"created": {"curves": ["l1"]}}),
                "solid.revolve" if args.get("operation").and_then(Value::as_str) == Some("new") => {
                    json!({"created_bodies": [args["body_name"]]})
                }
                _ => plugin_kit::component::stand_in(command).unwrap_or(Value::Null),
            };
            self.calls.push((command.to_string(), args));
            Ok(reply)
        }
    }

    /// The older tests build a loose insert on the origin, which is Insert only.
    fn loose(mut v: Value) -> Value {
        if v.get("create").is_none() {
            v["create"] = json!("Insert only");
        }
        v
    }

    fn commands(v: Value) -> (Value, Vec<(String, Value)>) {
        let p = insert::parse(&loose(v)).unwrap();
        let mut rec = Rec {
            calls: vec![],
            sketch: 0,
        };
        let summary = make_insert(&mut rec, &p).unwrap();
        (summary, rec.calls)
    }

    fn last<'a>(calls: &'a [(String, Value)], command: &str) -> &'a Value {
        &calls.iter().rfind(|(name, _)| name == command).unwrap().1
    }

    #[test]
    fn an_m3_insert_is_a_revolved_core_two_knurls_and_a_bore() {
        let (summary, calls) = commands(json!({}));
        let band = [
            "sketch.create",
            "sketch.line",
            "sketch.finish",
            "sketch.create",
            "sketch.line",
            "sketch.finish",
            "solid.sweep",
            "browser.visibility",
        ];
        let section = [
            "sketch.create",
            "sketch.line",
            "sketch.finish",
            "solid.revolve",
        ];
        let mut expected: Vec<&str> = vec![];
        expected.extend(section);
        expected.extend(band);
        expected.extend(band);
        expected.extend(section);
        expected.push("solid.hole");
        assert_eq!(
            calls.iter().map(|(c, _)| c.as_str()).collect::<Vec<_>>(),
            expected
        );
        let shape = knurl::shape(5.7, 4.6, 3.0, 4.0);
        // The core section lies in a plane through the axis, the depth along -Z.
        let plane = &calls[0].1["plane"];
        assert_eq!(plane["origin"], json!([0.0, 0.0, 0.0]));
        assert_eq!(plane["y_dir"], json!([0.0, 0.0, -1.0]));
        assert_eq!(calls[0].1["name"], "Insert M3 x 5.7: Core section");
        assert_eq!(calls[1].1["points"], json!(shape.core_profile()));
        assert_eq!(calls[1].1["closed"], true);
        let core = &calls[3].1;
        assert_eq!(core["sketch"], 1);
        assert_eq!(core["axis"], "y");
        assert_eq!(core["operation"], "new");
        assert_eq!(core["body_name"], "Insert M3 x 5.7");
        assert_eq!(core["name"], "Insert M3 x 5.7: Core");
        // Each band hides its own profile and path, so no point of either is picked
        // later to place a screw.
        let hidden: Vec<&Value> = calls
            .iter()
            .filter(|(c, _)| c == "browser.visibility")
            .map(|(_, a)| a)
            .collect();
        assert_eq!(hidden[0], &json!({"visible": false, "items": [2, 3]}));
        assert_eq!(hidden[1], &json!({"visible": false, "items": [4, 5]}));
        // The upper knurl starts on the face, the middle one past the groove.
        assert_eq!(calls[4].1["plane"]["origin"], json!([0.0, 0.0, 0.0]));
        assert_eq!(
            calls[12].1["plane"]["origin"],
            json!([0.0, 0.0, -shape.middle_start])
        );
        let upper = &calls[5].1["points"];
        assert_eq!(upper.as_array().unwrap().len(), 24);
        assert_eq!(upper[0][0], json!(shape.crest));
        assert_eq!(calls[13].1["points"][0][0], json!(shape.middle_crest));
        assert_eq!(calls[8].1["points"][1][1], json!(shape.upper));
        assert_eq!(calls[16].1["points"][1][1], json!(shape.middle));
        assert_eq!(calls[10].1["twist"], json!(shape.upper_twist));
        assert_eq!(calls[18].1["twist"], json!(shape.middle_twist));
        assert_eq!(calls[10].1["targets"], json!(["Insert M3 x 5.7"]));
        assert_eq!(calls[18].1["targets"], json!(["Insert M3 x 5.7"]));
        // The middle chamfer is cut out of the insert alone.
        assert_eq!(calls[21].1["points"], json!(shape.chamfer_cut()));
        let chamfer = &calls[23].1;
        assert_eq!(chamfer["sketch"], 6);
        assert_eq!(chamfer["operation"], "cut");
        assert_eq!(chamfer["targets"], json!(["Insert M3 x 5.7"]));
        assert_eq!(chamfer["name"], "Insert M3 x 5.7: Middle chamfer");
        let hole = &calls[24].1;
        assert_eq!(hole["position"], json!([0.0, 0.0, 0.0]));
        assert_eq!(hole["direction"], json!([0.0, 0.0, -1.0]));
        assert_eq!(hole["depth"], 5.7);
        assert_eq!(hole["thread"], "M3");
        assert_eq!(hole["modeled"], true);
        assert!(hole.get("diameter").is_none());
        assert_eq!(hole["targets"], json!(["Insert M3 x 5.7"]));
        assert_eq!(summary["thread"], "M3");
        assert_eq!(summary["diameter"], 4.6);
        assert_eq!(summary["length"], 5.7);
        assert_eq!(summary["blind_depth"], 6.7);
        assert_eq!(summary["size"], "M3 × 5.7");
        assert_eq!(summary["plastic_hole"], 4.0);
        assert_eq!(summary["min_wall"], 1.6);
        assert_eq!(
            summary["placed"],
            "on the origin, because no point was picked"
        );
        assert_eq!(summary["at"], json!([0.0, 0.0, 0.0]));
    }

    #[test]
    fn a_longer_insert_keeps_the_catalog_crest() {
        let (summary, calls) = commands(json!({"custom_length": 8}));
        let shape = knurl::shape(8.0, 4.6, 3.0, 4.0);
        assert_eq!(calls[3].0, "solid.revolve");
        assert_eq!(calls[1].1["points"], json!(shape.core_profile()));
        assert_eq!(*shape.core_profile().last().unwrap(), [0.0, 8.0]);
        assert_eq!(calls[5].1["points"][0][0], json!(2.3));
        assert_eq!(last(&calls, "solid.hole")["depth"], 8.0);
        assert_eq!(summary["diameter"], 4.6);
        assert_eq!(summary["length"], 8.0);
        assert_eq!(summary["blind_depth"], 9.0);
    }

    #[test]
    fn a_diameter_override_moves_the_crest() {
        let (summary, calls) = commands(json!({"custom_diameter": 5}));
        // A typed diameter keeps the row's 0.6 mm interference, so the pilot fits 4.4.
        let shape = knurl::shape(5.7, 5.0, 3.0, 4.4);
        assert_eq!(calls[1].1["points"], json!(shape.core_profile()));
        assert_eq!(calls[5].1["points"][0][0], json!(shape.crest));
        assert_eq!(summary["diameter"], 5.0);
        assert_eq!(summary["thread"], "M3");
        assert_eq!(
            last(&calls, "solid.hole")["targets"],
            json!(["Insert M3 x 5.7"])
        );
    }

    #[test]
    fn a_number_two_insert_is_a_plain_bore() {
        let (_, calls) = commands(json!({"size": "#2-56 × 3.2"}));
        assert_eq!(
            calls[1].1["points"].as_array().unwrap().last().unwrap()[1],
            3.2
        );
        let hole = last(&calls, "solid.hole");
        assert_eq!(hole["diameter"], json!(0.086 * 25.4 - 25.4 / 56.0));
        assert_eq!(hole["modeled"], false);
        assert!(hole.get("thread").is_none());
    }

    #[test]
    fn a_renamed_body_is_the_bore_target() {
        struct Renamed {
            calls: Vec<(String, Value)>,
            sketch: i64,
        }
        impl Runner for Renamed {
            fn site(&mut self, _: [f64; 2]) -> plugin_kit::Placement {
                plugin_kit::Placement::on_origin()
            }

            fn run(&mut self, command: &str, args: Value) -> Result<Value, String> {
                // Placing the fastener is checked on its own; these check the build.
                if let Some(reply) = plugin_kit::component::stand_in(command) {
                    return Ok(reply);
                }
                let reply = match command {
                    "sketch.create" => {
                        self.sketch += 1;
                        json!({"sketch": self.sketch})
                    }
                    "sketch.line" => json!({"created": {"curves": ["l1"]}}),
                    "solid.revolve"
                        if args.get("operation").and_then(Value::as_str) == Some("new") =>
                    {
                        json!({"created_bodies": ["Body1"]})
                    }
                    _ => plugin_kit::component::stand_in(command).unwrap_or(Value::Null),
                };
                self.calls.push((command.to_string(), args));
                Ok(reply)
            }
        }
        let p = insert::parse(&loose(json!({}))).unwrap();
        let mut rec = Renamed {
            calls: vec![],
            sketch: 0,
        };
        make_insert(&mut rec, &p).unwrap();
        assert_eq!(last(&rec.calls, "solid.hole")["targets"], json!(["Body1"]));
        assert_eq!(last(&rec.calls, "solid.sweep")["targets"], json!(["Body1"]));
        assert_eq!(
            last(&rec.calls, "solid.revolve")["targets"],
            json!(["Body1"])
        );
    }

    #[test]
    fn a_body_without_a_name_is_not_bored() {
        struct Mute(Vec<String>);
        impl Runner for Mute {
            fn site(&mut self, _: [f64; 2]) -> plugin_kit::Placement {
                plugin_kit::Placement::on_origin()
            }

            fn run(&mut self, command: &str, _args: Value) -> Result<Value, String> {
                // Placing the fastener is checked on its own; these check the build.
                if let Some(reply) = plugin_kit::component::stand_in(command) {
                    return Ok(reply);
                }
                self.0.push(command.to_string());
                Ok(match command {
                    "sketch.create" => json!({"sketch": 1}),
                    _ => plugin_kit::component::stand_in(command).unwrap_or(Value::Null),
                })
            }
        }
        let p = insert::parse(&loose(json!({}))).unwrap();
        let mut rec = Mute(vec![]);
        let err = make_insert(&mut rec, &p).unwrap_err();
        assert_eq!(err, "the insert body was not named");
        assert_eq!(
            rec.0,
            [
                "sketch.create",
                "sketch.line",
                "sketch.finish",
                "solid.revolve"
            ]
        );
    }

    #[test]
    fn a_named_point_puts_the_face_end_there() {
        struct Named(Vec<(String, Value)>);
        impl Runner for Named {
            fn site(&mut self, _: [f64; 2]) -> plugin_kit::Placement {
                plugin_kit::Placement::on_origin()
            }

            fn run(&mut self, command: &str, args: Value) -> Result<Value, String> {
                // Placing the fastener is checked on its own; these check the build.
                if let Some(reply) = plugin_kit::component::stand_in(command) {
                    return Ok(reply);
                }
                let reply = match command {
                    "sketch.inspect" => json!({
                        "name": "Holes",
                        "world_plane": {
                            "origin": [0.0, 0.0, 8.0],
                            "x_dir": [1.0, 0.0, 0.0],
                            "y_dir": [0.0, 1.0, 0.0]
                        },
                        "points": [{"id": "c1.center", "world": [12.0, 10.0, 8.0]}],
                        "curves": [{"id": "c1", "center": "c1.center"}]
                    }),
                    "sketch.create" => json!({"sketch": 5}),
                    "sketch.line" => json!({"created": {"curves": ["l1"]}}),
                    "solid.revolve"
                        if args.get("operation").and_then(Value::as_str) == Some("new") =>
                    {
                        json!({"created_bodies": ["Insert"]})
                    }
                    _ => plugin_kit::component::stand_in(command).unwrap_or(Value::Null),
                };
                self.0.push((command.to_string(), args));
                Ok(reply)
            }
        }
        let p = insert::parse(&loose(json!({"placement": [
            {"type": "external_sketch_curve", "sketch": 3, "id": "c1"}
        ]})))
        .unwrap();
        let mut rec = Named(vec![]);
        let summary = make_insert(&mut rec, &p).unwrap();
        assert_eq!(rec.0[0].0, "sketch.inspect");
        // The insert is built in its own component, its face end on the origin.
        assert_eq!(rec.0[1].1["plane"]["origin"], json!([0.0, 0.0, 0.0]));
        let hole = last(&rec.0, "solid.hole");
        assert_eq!(hole["position"], json!([0.0, 0.0, 0.0]));
        assert_eq!(hole["direction"], json!([0.0, 0.0, -1.0]));
        assert_eq!(summary["at"], json!([12.0, 10.0, 8.0]));
    }

    #[test]
    fn a_unified_thread_is_cut_unless_a_cosmetic_one_is_asked_for() {
        for modeled in [true, false] {
            let (summary, calls) =
                commands(json!({"size": "1/4-20 × 12.7", "thread_modeled": modeled}));
            let hole = last(&calls, "solid.hole");
            assert_eq!(hole["thread"], "1/4-20 UNC");
            assert_eq!(hole["modeled"], modeled);
            assert_eq!(summary["modeled"], modeled);
        }
    }

    #[test]
    fn a_custom_insert_is_described_by_what_was_built() {
        let said = |v: Value| {
            let p = insert::parse(&loose(v)).unwrap();
            let kind = provider::representation(&p).product.kind;
            description(&p, kind == parts::ProductKind::Custom)
        };
        assert_eq!(said(json!({})), "CNC Kitchen heat-set insert M3 × 5.7");
        assert_eq!(
            said(json!({"size": "M1.6 × 2.5"})),
            "Custom heat-set insert M1.6 × 2.5"
        );
        assert_eq!(
            said(json!({"size": "M10 × 12.7", "custom_thread": "m8X1"})),
            "Custom heat-set insert M8x1 x 12.7, 12.6 mm wide"
        );
        assert_eq!(
            said(json!({"custom_length": 7, "custom_diameter": 5})),
            "Custom heat-set insert M3 x 7, 5 mm wide"
        );
    }

    /// A plate with a sketch of two circles on its top face, both picked.
    struct Plate {
        calls: Vec<(String, Value)>,
        sketch: i64,
        /// What a hole reports as `changed_bodies`.
        changed: Value,
        /// Whether the plate is above its sketch, so the holes go up.
        above: bool,
    }
    impl Runner for Plate {
        fn site(&mut self, _: [f64; 2]) -> plugin_kit::Placement {
            plugin_kit::Placement::on_origin()
        }

        fn run(&mut self, command: &str, args: Value) -> Result<Value, String> {
            let reply = match command {
                "sketch.inspect" => json!({
                    "name": "Holes",
                    "world_plane": {"origin": [0.0, 0.0, 10.0], "x_dir": [1.0, 0.0, 0.0], "y_dir": [0.0, 1.0, 0.0]},
                    "points": [
                        {"id": "c1.center", "world": [10.0, 10.0, 10.0]},
                        {"id": "c2.center", "world": [30.0, 10.0, 10.0]}
                    ],
                    "curves": [{"id": "c1", "center": "c1.center"}, {"id": "c2", "center": "c2.center"}]
                }),
                "sketch.create" => {
                    self.sketch += 1;
                    json!({"sketch": self.sketch})
                }
                "sketch.line" => json!({"created": {"curves": ["l1"]}}),
                "solid.revolve" if args.get("operation").and_then(Value::as_str) == Some("new") => {
                    json!({"created_bodies": [format!("Insert{}", self.sketch)]})
                }
                "solid.hole" if args.get("sketch").is_some() => {
                    json!({"changed_bodies": self.changed})
                }
                "inspect.measure" if args.get("bodies").is_none() => {
                    let names = self.changed.as_array().unwrap();
                    json!({"bodies": names.iter().map(|name| json!({"name": name,
                        "definition": name})).collect::<Vec<_>>()})
                }
                "inspect.measure" => {
                    let bbox = json!({"min": [0.0, 0.0, 0.0], "max": [40.0, 20.0, 20.0]});
                    let names = args["bodies"].as_array().unwrap();
                    json!({"bodies": names.iter().map(|name| json!({"name": name,
                        "bbox": bbox})).collect::<Vec<_>>()})
                }
                "selection.get" => json!({"items": self.changed.as_array().unwrap().iter()
                    .map(|name| json!({"name": name})).collect::<Vec<_>>()}),
                "model.faces" => {
                    let z = if self.above { 13.35 } else { 6.65 };
                    let wall = |x: f64| {
                        json!({
                            "name": format!("Hole {x}"),
                            "centroid": [x, 10.0, z],
                            "cylinder": {"origin": [x, 10.0, 0.0], "axis": [0.0, 0.0, 1.0],
                                "radius": 2.0},
                        })
                    };
                    json!({"faces": [wall(10.0), wall(30.0)]})
                }
                _ => plugin_kit::component::stand_in(command).unwrap_or(Value::Null),
            };
            self.calls.push((command.to_string(), args));
            Ok(reply)
        }
    }

    /// Runs on the plate with both circles picked; `"placement": []` picks none.
    fn on_plate(v: Value, changed: Value) -> (Result<Value, String>, Vec<(String, Value)>) {
        plate_run(v, changed, false)
    }

    fn plate_run(
        mut v: Value,
        changed: Value,
        above: bool,
    ) -> (Result<Value, String>, Vec<(String, Value)>) {
        if v.get("placement").is_none() {
            v["placement"] = json!([
                {"type": "external_sketch_curve", "sketch": 4, "id": "c1"},
                {"type": "external_sketch_curve", "sketch": 4, "id": "c2"}
            ]);
        }
        let p = insert::parse(&v).unwrap();
        let mut rec = Plate {
            calls: vec![],
            sketch: 0,
            changed,
            above,
        };
        let made = make_insert(&mut rec, &p);
        (made, rec.calls)
    }

    #[test]
    fn two_selected_circles_get_one_hole_feature_and_two_inserts() {
        let (summary, calls) = on_plate(json!({}), json!(["Plate"]));
        let summary = summary.unwrap();
        // The holes come before any insert body exists.
        assert_eq!(calls[0].0, "sketch.inspect");
        assert_eq!(calls[1].0, "solid.hole");
        let hole = &calls[1].1;
        assert_eq!(hole["sketch"], "Holes");
        assert_eq!(hole["points"], json!(["c1.center", "c2.center"]));
        assert_eq!(hole["diameter"], 4.0);
        assert_eq!(hole["depth"], 6.7);
        assert!(hole.get("targets").is_none());
        let bodies: Vec<&Value> = calls
            .iter()
            .filter(|(name, args)| name == "solid.revolve" && args["operation"] == "new")
            .map(|(_, args)| &args["body_name"])
            .collect();
        // One insert is built, and placed with its face end on each circle.
        assert_eq!(bodies, [&json!("Insert M3 x 5.7")]);
        let placed: Vec<&Value> = calls
            .iter()
            .filter(|(name, _)| name == "occurrence.move")
            .map(|(_, args)| &args["to_matrix"])
            .collect();
        assert_eq!(
            placed,
            [
                &json!([
                    [1.0, 0.0, 0.0, 10.0],
                    [0.0, 1.0, 0.0, 10.0],
                    [0.0, 0.0, 1.0, 10.0]
                ]),
                &json!([
                    [1.0, 0.0, 0.0, 30.0],
                    [0.0, 1.0, 0.0, 10.0],
                    [0.0, 0.0, 1.0, 10.0]
                ]),
            ]
        );
        // The bore drills the insert, not the plate.
        let bores: Vec<&Value> = calls
            .iter()
            .filter(|(name, args)| name == "solid.hole" && args.get("sketch").is_none())
            .map(|(_, args)| &args["targets"])
            .collect();
        assert_eq!(bores, [&json!(["Insert1"])]);
        assert_eq!(summary["component"]["component"], "Insert M3 x 5.7");
        assert_eq!(summary["count"], 2);
        assert_eq!(summary["drilled"], json!(["Plate"]));
        assert_eq!(summary["hole"]["diameter"], 4.0);
        assert_eq!(summary["placed"], "on the picked sketch point");
    }

    #[test]
    fn an_insert_faces_the_way_its_hole_went() {
        let moved = |above: bool| {
            let (made, calls) = plate_run(json!({}), json!(["Plate"]), above);
            made.unwrap();
            last(&calls, "occurrence.move")["to_matrix"].clone()
        };
        assert_eq!(
            moved(false),
            json!([
                [1.0, 0.0, 0.0, 30.0],
                [0.0, 1.0, 0.0, 10.0],
                [0.0, 0.0, 1.0, 10.0]
            ])
        );
        // The part is above its sketch: the insert is turned over, about its own x.
        assert_eq!(
            moved(true),
            json!([
                [1.0, 0.0, 0.0, 30.0],
                [0.0, -1.0, 0.0, 10.0],
                [0.0, 0.0, -1.0, 10.0]
            ])
        );
        // Nothing was drilled, so there is no hole to follow.
        let (_, calls) = on_plate(json!({"create": "Insert only"}), json!(["Plate"]));
        assert!(!calls.iter().any(|(command, _)| command == "model.faces"));
    }

    /// The one hole call for a JLC3DP type, and the reply.
    fn jlc_hole(size: &str) -> (Value, Value) {
        let (summary, calls) = on_plate(
            json!({"supplier": insert::JLC3DP, "size": size, "create": "Hole only"}),
            json!(["Plate"]),
        );
        assert_eq!(calls.len(), 2);
        (calls[1].1.clone(), summary.unwrap())
    }

    #[test]
    fn a_jlc3dp_hole_is_the_one_its_drawing_shows() {
        let (hole, summary) = jlc_hole("M4*5*8");
        assert_eq!(
            (&hole["diameter"], &hole["depth"]),
            (&json!(4.6), &json!(10.0))
        );
        assert!(hole.get("type").is_none());
        assert_eq!(hole["name"], "JLC3DP hole M4*5*8");
        assert_eq!(summary["supplier"], "JLC3DP");
        assert_eq!(summary["min_wall"], 3.0);
        assert_eq!(summary["blind_depth"], 10.0);
        let note = summary["note"].as_str().unwrap();
        assert!(note.contains("give M4*5*8 at each hole"), "{note}");
        // The counterbore is on top of the 7 mm the table gives.
        let (hole, summary) = jlc_hole("TTH-M3*6.25-HD4.7");
        assert_eq!(hole["type"], "counterbore");
        assert_eq!(
            (&hole["cb_diameter"], &hole["cb_depth"]),
            (&json!(4.7), &json!(1.0))
        );
        assert_eq!(
            (&hole["diameter"], &hole["depth"]),
            (&json!(4.0), &json!(8.0))
        );
        assert_eq!(summary["hole"]["depth"], 8.0);
        assert_eq!(summary["hole"]["cb_depth"], 1.0);
    }

    #[test]
    fn a_seated_flange_puts_the_insert_below_the_picked_point() {
        let heights = |size: &str| {
            let (summary, calls) = on_plate(
                json!({"supplier": insert::JLC3DP, "size": size}),
                json!(["Plate"]),
            );
            let summary = summary.unwrap();
            // The reply still gives the point that was picked.
            assert_eq!(summary["at"], json!([10.0, 10.0, 10.0]));
            let z = last(&calls, "occurrence.move")["to_matrix"][2][3].as_f64();
            (z.unwrap(), summary["seat_depth"].as_f64().unwrap())
        };
        let (z, seat) = heights("ELH1-M3*5.8*0.56-HD5.56");
        assert!((z - 9.76).abs() < 1e-9 && (seat - 0.24).abs() < 1e-9);
        assert_eq!(heights("TTH-M3*6.25-HD4.7"), (10.0, 0.0));
        assert_eq!(heights("M3*4*5"), (10.0, 0.0));
    }

    #[test]
    fn every_jlc3dp_reply_says_which_fields_have_no_effect() {
        for create in ["Insert only", "Hole and insert"] {
            // Nothing is picked, so the second also says that no hole was drilled.
            let (summary, _) = commands(json!({"supplier": insert::JLC3DP, "create": create}));
            let note = summary["note"].as_str().unwrap();
            for key in insert::CNC_KITCHEN_ONLY {
                assert!(note.contains(key), "{note}");
            }
            assert_eq!(
                note.contains("no hole was drilled"),
                create != "Insert only"
            );
        }
    }

    #[test]
    fn a_jlc3dp_insert_is_its_core_its_knurls_a_bore_and_a_slot() {
        let features = |size: &str| -> Vec<(String, String)> {
            let (_, calls) = commands(json!({"supplier": insert::JLC3DP, "size": size}));
            calls
                .iter()
                .filter(|(command, _)| command.starts_with("solid."))
                .map(|(command, args)| {
                    let name = args["name"].as_str().unwrap();
                    (
                        command.clone(),
                        name.split_once(": ").unwrap().1.to_string(),
                    )
                })
                .collect()
        };
        let list = |items: &[(&str, &str)]| -> Vec<(String, String)> {
            items
                .iter()
                .map(|(c, n)| (c.to_string(), n.to_string()))
                .collect()
        };
        assert_eq!(
            features("M3*4*5"),
            list(&[
                ("solid.revolve", "Core"),
                ("solid.sweep", "Knurl 1"),
                ("solid.sweep", "Knurl 2"),
                ("solid.hole", "Bore"),
            ])
        );
        assert_eq!(
            features("TTH-M3*6.25-HD4.7"),
            list(&[("solid.revolve", "Core"), ("solid.hole", "Bore")])
        );
        assert_eq!(
            features("DPLK-M3"),
            list(&[
                ("solid.revolve", "Core"),
                ("solid.sweep", "Knurl"),
                ("solid.hole", "Bore"),
                ("solid.sweep", "Slot"),
            ])
        );
        let (_, calls) = commands(json!({"supplier": insert::JLC3DP, "size": "DPLK-M3"}));
        assert_eq!(last(&calls, "solid.sweep")["operation"], "cut");
        assert_eq!(
            last(&calls, "solid.sweep")["targets"],
            json!(["Insert JLC M3 x 5.8"])
        );
    }

    #[test]
    fn the_run_line_gives_the_whole_hole_depth() {
        let line = |v: Value| describe(&insert::parse(&v).unwrap());
        assert_eq!(line(json!({})), "Hole and insert: M3 insert, 5.7 mm");
        assert_eq!(
            line(json!({"supplier": "JLC3DP", "size": "ELH1-M3*5.8*0.56-HD5.56"})),
            "Hole and insert: JLC3DP ELH1-M3*5.8*0.56-HD5.56, hole 3.8 mm wide and 7.8 mm deep; keep 3 mm of plastic around it"
        );
        assert_eq!(
            line(json!({"supplier": "JLC3DP", "create": "Insert only"})),
            "Insert only: JLC3DP M3*4*5"
        );
    }

    #[test]
    fn hole_only_builds_no_insert() {
        let (summary, calls) = on_plate(json!({"create": "Hole only"}), json!(["Plate"]));
        assert_eq!(
            calls.iter().map(|(c, _)| c.as_str()).collect::<Vec<_>>(),
            ["sketch.inspect", "solid.hole"]
        );
        assert_eq!(summary.unwrap()["create"], "Hole only");
    }

    #[test]
    fn a_glue_in_hole_is_a_counterbore_and_a_pilot_from_its_floor() {
        let (_, calls) = on_plate(
            json!({"create": "Hole only", "hole_type": insert::STEPPED}),
            json!(["Plate"]),
        );
        let upper = &calls[1].1;
        assert_eq!(upper["type"], "counterbore");
        assert_eq!(upper["cb_diameter"], 4.6);
        assert_eq!(upper["cb_depth"], 1.7);
        assert_eq!(upper["diameter"], 4.4);
        assert_eq!(upper["depth"], 4.2);
        let pilot = &calls[2].1;
        assert_eq!(pilot["diameter"], 4.0);
        assert_eq!(pilot["points"], json!(["c1.center", "c2.center"]));
        // 6.7 mm from the surface is 2.5 mm below the step at 4.2 mm.
        assert!((pilot["depth"].as_f64().unwrap() - 2.5).abs() < 1e-9);
    }

    #[test]
    fn a_through_hole_that_reaches_a_second_body_is_refused() {
        let (made, _) = on_plate(json!({"hole_depth": "Through"}), json!(["Plate"]));
        assert!(made.is_ok());
        let (made, calls) = on_plate(json!({"hole_depth": "Through"}), json!(["Plate", "Under"]));
        let err = made.unwrap_err();
        assert!(err.starts_with("hole_depth: "), "{err}");
        assert!(err.contains("Plate, Under"), "{err}");
        assert!(calls[1].1.get("depth").is_none());
        // A blind hole across two parts is what was asked for.
        let (made, _) = on_plate(json!({}), json!(["Plate", "Under"]));
        assert!(made.is_ok());
        let (made, _) = on_plate(json!({}), json!([]));
        assert!(made.unwrap_err().starts_with("placement: "));
    }

    #[test]
    fn the_default_with_nothing_selected_makes_a_loose_insert() {
        let p = insert::parse(&json!({})).unwrap();
        let mut rec = Rec {
            calls: vec![],
            sketch: 0,
        };
        let summary = make_insert(&mut rec, &p).unwrap();
        // No hole is drilled, and the insert sits on the origin.
        assert!(!rec
            .calls
            .iter()
            .any(|(c, args)| c == "solid.hole" && args.get("sketch").is_some()));
        assert_eq!(
            last(&rec.calls, "solid.hole")["targets"],
            json!(["Insert M3 x 5.7"])
        );
        assert_eq!(summary["hole"], Value::Null);
        assert_eq!(summary["drilled"], json!([]));
        assert_eq!(summary["note"], insert::CREATE.skipped());
        assert_eq!(
            summary["placed"],
            "on the origin, because no point was picked"
        );
        // Insert only says nothing about a hole it was not asked for.
        let (summary, _) = commands(json!({}));
        assert_eq!(summary["note"], Value::Null);
    }

    #[test]
    fn a_hole_only_with_nothing_selected_says_what_to_select() {
        let p = insert::parse(&json!({"create": "Hole only"})).unwrap();
        let mut rec = Rec {
            calls: vec![],
            sketch: 0,
        };
        let err = make_insert(&mut rec, &p).unwrap_err();
        assert!(err.starts_with("placement: pick"), "{err}");
        assert!(err.contains("Insert only"), "{err}");
        assert!(rec.calls.is_empty());
    }

    #[test]
    fn the_manifest_asks_for_a_catalog_size() {
        let manifest: Value = serde_json::from_str(include_str!("../plugin.json")).unwrap();
        assert_eq!(manifest["id"], "techsquid-inserts");
        assert_eq!(manifest["name"], "Heat-set inserts");
        let description = manifest["description"].as_str().unwrap();
        assert!(description.chars().count() <= 240, "{description}");
        let entry = &manifest["runtime"]["entries"][0];
        assert_eq!(entry["name"], "make-insert");
        // The menu row, the dialog title and the status line all use this name.
        assert_eq!(
            entry["slots"],
            json!([{"kind": "menu", "name": "Heat-set insert"}])
        );
        let schema = &entry["input_schema"];
        // A form with conditional fields enforces `required` on a program's run too, and
        // a run may leave every field out.
        assert!(schema.get("required").is_none());
        assert_eq!(schema["x-solidcraft-field-order"], "declared");
        let props = &schema["properties"];
        assert_eq!(props["size"]["default"], catalog::DEFAULT_SIZE);
        assert_eq!(props["thread_modeled"]["default"], true);
        assert_eq!(props["create"]["default"], "Hole and insert");
        let form = plugin_kit::form::Form::of(include_str!("../plugin.json"), "make-insert");
        let hole_types = [insert::STRAIGHT, insert::STEPPED].map(|name| json!(name));
        assert_eq!(form.choices("hole_type"), hole_types);
        assert_eq!(props["hole_adjust"]["maximum"], insert::MAX_ADJUST);
        // Every choice the dialog offers is one the plugin takes.
        for key in ["create", "hole_type", "hole_depth"] {
            for choice in form.choices(key) {
                insert::parse(&json!({ key: choice })).unwrap();
            }
        }
        let jlc3dp = json!({"field": "supplier", "eq": insert::JLC3DP});
        let cnc_kitchen = json!({"not": jlc3dp});
        // JLC3DP decides the hole and the sizes, so the dialog hides those fields.
        for key in props.as_object().unwrap().keys() {
            let hidden = insert::CNC_KITCHEN_ONLY.contains(&key.as_str());
            assert_eq!(
                form.shows(key, &json!({"supplier": insert::JLC3DP})),
                !hidden,
                "{key}"
            );
            assert!(form.shows(key, &json!({})), "{key}");
        }
        assert_eq!(props["supplier"]["default"], insert::CNC_KITCHEN);
        assert_eq!(props["supplier"]["oneOf"][1]["const"], insert::JLC3DP);
        assert_eq!(
            props["size"]["x-solidcraft-defaults"],
            json!([{"when": jlc3dp, "value": jlc::DEFAULT_PART}])
        );
        // Every size is offered with the one supplier that takes it.
        for option in props["size"]["oneOf"].as_array().unwrap() {
            let from_jlc = option["x-solidcraft-when"] == jlc3dp;
            assert!(from_jlc || option["x-solidcraft-when"] == cnc_kitchen);
            for (supplier, takes) in [(insert::JLC3DP, from_jlc), (insert::CNC_KITCHEN, !from_jlc)]
            {
                let v =
                    json!({"supplier": supplier, "size": option["const"], "thread_modeled": false});
                assert_eq!(insert::parse(&v).is_ok(), takes, "{v}");
            }
        }
        let expected: std::collections::BTreeSet<_> = [
            "inspect.measure",
            "model.faces",
            "select.set",
            "selection.get",
            "sketch.inspect",
            "sketch.create",
            "sketch.line",
            "sketch.finish",
            "solid.revolve",
            "solid.sweep",
            "browser.visibility",
            "solid.hole",
            "solid.move",
            "component.list",
            "component.create",
            "component.metadata",
            "component.metadata.set",
            "component.activate",
            "occurrence.copy",
            "occurrence.move",
            "occurrence.reparent",
            "timeline.group",
        ]
        .into_iter()
        .chain(fasten::commands())
        .chain([plugin_kit::host::PREVIEW])
        .collect();
        assert_eq!(manifest["runtime"]["commands"], json!(expected));
    }

    /// A design that already holds bodies. It records the body name each new body asks for.
    struct Taken {
        names: Vec<String>,
        asked: Vec<String>,
        sketch: i64,
    }
    impl Runner for Taken {
        fn site(&mut self, _: [f64; 2]) -> plugin_kit::Placement {
            plugin_kit::Placement::on_origin()
        }

        fn run(&mut self, command: &str, args: Value) -> Result<Value, String> {
            // Include the pre-existing bodies in the same inventory the library reads.
            if command == "component.list" {
                let mut reply = fasten::stand_in(command).unwrap();
                reply["components"].as_array_mut().unwrap().push(json!({
                    "id":0,"name":"Design","bodies":self.names,"features":[],
                    "sketches":[],"construction":[],"children":[],"occurrences":[]
                }));
                return Ok(reply);
            }
            // The drilled body is away from the points, so it has no hole to follow.
            if command == "inspect.measure" {
                return Ok(json!({"bodies": [{"name": "Base", "definition": "Base",
                    "bbox": {"min": [0.0, 0.0, 90.0], "max": [1.0, 1.0, 99.0]}}]}));
            }
            if let Some(reply) = fasten::stand_in(command) {
                return Ok(reply);
            }
            Ok(match command {
                "sketch.create" => {
                    self.sketch += 1;
                    json!({"sketch": self.sketch})
                }
                "sketch.line" => json!({"created": {"curves": ["l1"]}}),
                "sketch.inspect" => json!({
                    "name": "Points",
                    "world_plane": {"x_dir": [1.0, 0.0, 0.0], "y_dir": [0.0, 1.0, 0.0]},
                    "points": [
                        {"id": "a", "world": [10.0, 0.0, 5.0]},
                        {"id": "b", "world": [20.0, 0.0, 5.0]},
                    ],
                    "curves": [],
                }),
                "solid.hole" if args.get("sketch").is_some() => {
                    json!({"changed_bodies": ["Base"]})
                }
                _ if args.get("operation").and_then(Value::as_str) == Some("new")
                    && args.get("body_name").is_some() =>
                {
                    let name = args["body_name"].as_str().unwrap().to_string();
                    self.asked.push(name.clone());
                    self.names.push(name.clone());
                    json!({"created_bodies": [name]})
                }
                _ => plugin_kit::component::stand_in(command).unwrap_or(Value::Null),
            })
        }
    }

    fn design(names: &[&str]) -> Taken {
        Taken {
            names: names.iter().map(|n| n.to_string()).collect(),
            asked: vec![],
            sketch: 0,
        }
    }

    /// The budget a run reserves for a new part is its counted build, and the largest
    /// build in the catalog leaves room for the most points a run takes.
    #[test]
    fn the_counted_build_is_the_build_the_host_gets() {
        use plugin_kit::component::{creation_calls, site_at, MAX_PLACEMENTS, SEAL_CALLS};
        let manifest: Value = serde_json::from_str(include_str!("../plugin.json")).unwrap();
        let sizes = &manifest["runtime"]["entries"][0]["input_schema"]["properties"]["size"];
        let mut largest = 0;
        for option in sizes["oneOf"].as_array().unwrap() {
            let size = &option["const"];
            let supplier = match jlc::find(size.as_str().unwrap()) {
                Some(_) => insert::JLC3DP,
                None => insert::CNC_KITCHEN,
            };
            for modeled in [true, false] {
                let v =
                    loose(json!({"supplier": supplier, "size": size, "thread_modeled": modeled}));
                let Ok(p) = insert::parse(&v) else {
                    // Only the size SolidCraft has no tap for refuses a modeled one.
                    assert!(modeled && size == "#2-56 × 3.2", "{v}");
                    continue;
                };
                let site = Site::for_thread(p.modeled && p.plain_bore.is_none());
                let mut rec = Rec {
                    calls: vec![],
                    sketch: 0,
                };
                build_insert(&mut rec, &p, &site_at(site.of(1)), "Part").unwrap();
                let counted =
                    creation_calls(site, |mut r, at, name| build_insert(&mut r, &p, at, name))
                        .unwrap();
                assert_eq!(counted, rec.calls.len() + SEAL_CALLS, "{v}");
                largest = largest.max(counted);
            }
        }
        // Reading the design and the reply take 20 commands, each placement three.
        assert!(largest + 3 * MAX_PLACEMENTS + 28 <= 248, "{largest}");
    }

    /// A taken name makes the host number the body, and that number changes on a rebuild.
    /// A run builds one insert, whatever the number of points.
    #[test]
    fn every_new_insert_asks_for_a_free_body_name() {
        let p = insert::parse(&json!({"placement": [
            {"type": "external_sketch_point", "sketch": "Points", "id": "a"},
            {"type": "external_sketch_point", "sketch": "Points", "id": "b"}
        ]}))
        .unwrap();
        let mut host = design(&["Base"]);
        make_insert(&mut host, &p).unwrap();
        make_insert(&mut host, &p).unwrap();
        assert_eq!(host.asked, ["Insert M3 x 5.7", "Insert M3 x 5.7 (2)"]);
    }

    #[test]
    fn a_body_name_is_the_thread_and_length_built() {
        let base = |v: Value| body_base(&insert::parse(&loose(v)).unwrap());
        assert_eq!(base(json!({})), "Insert M3 x 5.7");
        assert_eq!(base(json!({"size": "M3 × 3 short"})), "Insert M3 x 3");
        assert_eq!(
            base(json!({"size": "#4-40 × 5.7"})),
            "Insert #4-40 UNC x 5.7"
        );
        assert_eq!(base(json!({"custom_length": 8})), "Insert M3 x 8");
        // Each JLC3DP type has its own name, and none is a CNC Kitchen insert's.
        let mut names = std::collections::BTreeSet::new();
        for insert in &jlc::ALL {
            let name = base(json!({"supplier": insert::JLC3DP, "size": insert.part}));
            assert!(name.starts_with("Insert JLC ") && names.insert(name));
        }
        assert!(names.contains("Insert JLC M3 x 5") && names.contains("Insert JLC M3 x 6.36"));
    }

    #[test]
    fn every_feature_of_an_insert_starts_with_its_body_name() {
        let (_, calls) = commands(json!({}));
        for (command, args) in &calls {
            if let Some(name) = args.get("name").and_then(Value::as_str) {
                assert!(
                    name.starts_with("Insert M3 x 5.7: "),
                    "{command} is named {name}"
                );
            }
        }
    }

    #[test]
    fn a_hole_names_its_kind_and_the_insert() {
        let named_hole = |v: Value, feature: &str| {
            let p = insert::parse(&v).unwrap();
            hole_name(&p, p.cut.as_ref().unwrap(), feature)
        };
        assert_eq!(named_hole(json!({}), "hole"), "Heat-set hole M3 x 5.7");
        let stepped = json!({"hole_type": insert::STEPPED});
        assert_eq!(named_hole(stepped.clone(), "hole"), "Glue-in hole M3 x 5.7");
        assert_eq!(named_hole(stepped, "pilot"), "Glue-in pilot M3 x 5.7");
    }
}

plugin_kit::guest! {
    manifest: include_str!("../plugin.json"),
    entries: [{
        entry: "make-insert",
        noun: "insert",
        parse: crate::insert::parse,
        make: crate::make_insert,
        describe: crate::describe,
    }],
}

plugin_kit::dialog_hook! { "make-insert" => crate::hints::patches }
