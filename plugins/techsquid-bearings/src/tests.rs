use super::*;
use bearings::csk::{Csk, Geometry, Keyway};
use clutch::{BOTH, CUSTOM, INNER, NONE, OUTER};
use plugin_kit::form::Form;

const CHOICES: [&str; 5] = ["type", "bore", "diameter", "keyways", "closure"];

fn form() -> Form {
    Form::of(MANIFEST, ENTRY)
}

fn error(params: Value) -> FieldError {
    parse(&params).err().expect("a refused run")
}

fn clutch_of(mut params: Value) -> Geometry {
    params["type"] = json!(CLUTCH);
    match parse(&params).map(|p| p.part) {
        Ok(Part::Clutch(geometry)) => geometry,
        other => panic!("{params}: {other:?}"),
    }
}

fn clutch_error(mut params: Value) -> FieldError {
    params["type"] = json!(CLUTCH);
    error(params)
}

/// Every listed part, as the form's choices name it.
fn listed_parts() -> Vec<(Value, Part)> {
    let balls = bearings::ALL.into_iter().map(|b| {
        let d = b.dimensions();
        let choices = json!({"type": BALL, "bore": d.bore.to_string(),
            "diameter": d.diameter.to_string(), "closure": b.closure().label()});
        (choices, Part::Bearing(b))
    });
    let clutches = csk::ALL.into_iter().map(|c| {
        let (d, g) = (c.dimensions(), c.geometry());
        let choices = json!({"type": CLUTCH, "bore": d.bore.to_string(),
            "diameter": d.diameter.to_string(), "keyways": clutch::keyways_label(&g),
            "closure": clutch::closure_label(g.closure)});
        (choices, Part::Clutch(g))
    });
    balls.chain(clutches).collect()
}

#[test]
fn manifest_identifies_the_plugin() {
    let m: Value = serde_json::from_str(MANIFEST).unwrap();
    assert_eq!(m["id"], PLUGIN);
}

#[test]
fn the_choices_name_every_listed_part_and_no_two_alike() {
    let form = form();
    let parts = listed_parts();
    assert_eq!(parts.len(), 29 + 55);
    for (i, (choices, expected)) in parts.iter().enumerate() {
        assert!(form.allows(choices), "{choices}");
        assert_eq!(&parse(choices).unwrap().part, expected, "{choices}");
        assert!(parts[..i].iter().all(|(other, _)| other != choices));
        // What the dialog sends, keyway sizes included, is the listed part unchanged.
        let opened = form.opened(choices);
        assert_eq!(&parse(&opened).unwrap().part, expected, "{opened}");
    }
}

#[test]
fn whatever_the_dialog_offers_is_a_part() {
    let form = form();
    let listed = listed_parts();
    let runs = form.runs(json!({}), &CHOICES);
    let mut reached = vec![];
    for run in runs.iter().filter(|run| form.allows(run)) {
        let opened = form.opened(run);
        // A bore change resets an outside diameter that no longer exists.
        if !form.allows(&opened) {
            continue;
        }
        let made = part(&opened).unwrap_or_else(|e| panic!("{opened}: {}", e.reason));
        match &made {
            Part::Clutch(g) if g.designation.is_none() => assert_eq!(run["bore"], CUSTOM),
            _ => assert!(listed.iter().any(|(_, part)| *part == made), "{opened}"),
        }
        if !reached.contains(&made) {
            reached.push(made);
        }
    }
    let custom = clutch::KEYWAYS.len() * csk::Closure::ALL.len();
    assert_eq!(reached.len(), listed.len() + custom);
}

#[test]
fn a_hidden_field_is_never_needed_and_a_withheld_choice_never_builds() {
    let form = form();
    assert!(form.schema().get("required").is_none());
    let runs = form.runs(json!({}), &CHOICES);
    let values = |key: &str| match key {
        "diameter" => vec![json!("22"), json!("30")],
        "keyways" => vec![json!(INNER), json!(BOTH)],
        _ => vec![json!(1.5), json!(2.0)],
    };
    let seen = form.check(&runs, values, part);
    assert_eq!(
        Vec::from_iter(seen.hidden),
        [
            "custom_bore",
            "custom_diameter",
            "custom_width",
            "diameter",
            "inner_keyway_angle",
            "inner_keyway_depth",
            "inner_keyway_width",
            "keyways",
            "outer_keyway_angle",
            "outer_keyway_depth",
            "outer_keyway_width",
            "result_width"
        ]
    );
    for closure in ["Sealed", "Sealed one side", "Open"] {
        assert!(seen.withheld.contains(&format!("closure: \"{closure}\"")));
    }
}

#[test]
fn an_untouched_dialog_makes_the_608_it_names() {
    let form = form();
    let opened = form.opened(&json!({}));
    assert_eq!(
        opened,
        json!({"type": BALL, "bore": "8", "diameter": "22",
        "closure": "Shielded", "result": "B608ZZ", "result_width": "7 mm"})
    );
    let made = parse(&opened).unwrap().part;
    assert_eq!(made, Part::Bearing(Bearing::MisumiB608zz));
    assert_eq!(made, parse(&json!({})).unwrap().part);
    // The clutch of the same bore opens without keyways.
    let clutch = form.opened(&json!({"type": CLUTCH}));
    assert_eq!(
        parse(&clutch).unwrap().part,
        Part::Clutch(Csk::Csk8.geometry())
    );
}

/// A run that names no outside diameter gets the smallest, as the dialog does.
#[test]
fn a_bore_starts_at_its_smallest_outside_diameter() {
    for (kind, bore, diameter) in [
        (BALL, "5", "10"),
        (BALL, "10", "26"),
        (BALL, "20", "42"),
        (CLUTCH, "20", "47"),
    ] {
        let run = json!({"type": kind, "bore": bore});
        assert_eq!(form().opened(&run)["diameter"], diameter);
        let mut named = run.clone();
        named["diameter"] = json!(diameter);
        assert_eq!(
            parse(&run).unwrap().part,
            parse(&named).unwrap().part,
            "{run}"
        );
    }
}

#[test]
fn the_result_rows_name_the_part_and_its_width() {
    let shown = |v: Value| {
        let rows = result(&v);
        ["result", "result_width"].map(|row| rows[row]["value"].as_str().unwrap().to_string())
    };
    assert_eq!(shown(json!({})), ["B608ZZ", "7 mm"]);
    let sealed = json!({"type": CLUTCH, "bore": "12", "keyways": INNER, "closure": "Sealed"});
    assert_eq!(shown(sealed), ["CSK12P-2RS", "14 mm"]);
    let shallow =
        json!({"type": CLUTCH, "bore": "12", "keyways": INNER, "inner_keyway_depth": 1.2});
    assert_eq!(shown(shallow), ["Custom clutch", "10 mm"]);
    let typed = json!({"type": CLUTCH, "bore": CUSTOM, "custom_bore": 13});
    assert_eq!(shown(typed), ["Custom clutch", "10 mm"]);
    // Half-made picks are left to Run, and a refused size names no part.
    assert_eq!(shown(json!({"placement": [1]})), ["B608ZZ", "7 mm"]);
    let wide = json!({"type": CLUTCH, "bore": CUSTOM, "custom_bore": 40});
    assert_eq!(shown(wide), [NO_PART, ""]);
    // Older rows, sent with a run, change nothing.
    let stale = json!({"bore": "6", "result": "B608ZZ", "result_width": "7 mm"});
    assert_eq!(
        parse(&stale).unwrap().part,
        Part::Bearing(Bearing::MisumiB626zz)
    );
}

/// SolidCraft 0.68 cuts off a longer text in the dialog's box.
#[test]
fn every_listed_name_fits_its_row() {
    let bearings = bearings::ALL.into_iter().map(Part::Bearing);
    let clutches = bearings::csk::ALL.map(|c| Part::Clutch(c.geometry()));
    for part in bearings.chain(clutches) {
        for text in result_rows(&part) {
            assert!(text.chars().count() <= 14, "{text}");
        }
    }
    assert!(NO_PART.len() <= 14);
}

#[test]
fn sizes_that_do_not_exist_name_those_that_do() {
    for (params, field, reason) in [
        (json!({"type": "Roller"}), "type", "Ball bearing"),
        (
            json!({"bore": "7"}),
            "bore",
            "5, 6, 8, 10, 12, 15, 17, 20 mm",
        ),
        (json!({"bore": "25"}), "bore", "ball bearings"),
        (json!({"bore": CUSTOM}), "bore", "ball bearings"),
        (
            json!({"bore": "17", "diameter": "47"}),
            "diameter",
            "35, 40 mm",
        ),
        (json!({"closure": "Open"}), "closure", "6 mm"),
        (json!({"closure": "Lip seals"}), "closure", "Shielded"),
    ] {
        let err = error(params);
        assert_eq!(err.field, field);
        assert!(err.reason.contains(reason), "{}", err.reason);
    }
    for (params, field, reason) in [
        (json!({"bore": "6"}), "bore", "one-way clutches"),
        (json!({"bore": "12", "diameter": "28"}), "diameter", "32 mm"),
        (json!({"bore": "12", "keyways": OUTER}), "keyways", "Custom"),
        (
            json!({"bore": "12", "keyways": "Enabled"}),
            "keyways",
            "listed",
        ),
        (
            json!({"bore": "10", "closure": "Sealed"}),
            "closure",
            "Sealed",
        ),
        (
            json!({"bore": "12", "closure": "Open"}),
            "closure",
            "Sealed",
        ),
    ] {
        let err = clutch_error(params);
        assert_eq!(err.field, field);
        assert!(err.reason.contains(reason), "{}", err.reason);
    }
}

#[test]
fn retired_fields_are_refused() {
    for (field, value) in [
        ("find_by", json!("Size")),
        ("start_from", json!("Listed clutch")),
        ("size", json!("608")),
        ("match_bore", json!(8)),
        ("narrow_by_closure", json!("Any")),
        ("inner_keyway", json!("Enabled")),
        ("outer_keyway", json!("None")),
        ("part_number", json!("CL-12")),
    ] {
        let err = error(json!({field: value}));
        assert_eq!(err.field, field);
    }
}

#[test]
fn typed_sizes_make_a_clutch_with_no_listed_name() {
    let start = clutch_of(json!({"bore": CUSTOM}));
    assert_eq!(
        [start.bore, start.diameter, start.width],
        [12.0, 32.0, 10.0]
    );
    let g = clutch_of(
        json!({"bore": CUSTOM, "custom_bore": 9, "custom_diameter": 25,
        "custom_width": 12, "keyways": OUTER, "outer_keyway_width": 3, "outer_keyway_depth": 0.7,
        "closure": "Sealed one side"}),
    );
    assert_eq!([g.bore, g.diameter, g.width], [9.0, 25.0, 12.0]);
    assert_eq!(g.closure, csk::Closure::SingleLipSeal);
    assert!(g.designation.is_none() && g.inner_keyway.is_none());
    let keyway = Keyway {
        width: 3.0,
        depth: 0.7,
        angle_degrees: 180.0,
    };
    assert_eq!(g.outer_keyway, Some(keyway));
    let restored: Geometry = serde_json::from_value(serde_json::to_value(&g).unwrap()).unwrap();
    assert_eq!(g, restored);
    // Even at a listed clutch's sizes.
    let same = clutch_of(json!({"bore": CUSTOM, "keyways": BOTH}));
    assert!(same.designation.is_none() && same.customized());
}

/// Sealing a clutch picks the wider listed one, not a thin one with seals.
#[test]
fn a_sealed_clutch_has_the_listed_width() {
    let width = |closure: &str| clutch_of(json!({"bore": "12", "closure": closure})).width;
    assert_eq!([width("Shielded"), width("Sealed")], [10.0, 14.0]);
}

#[test]
fn a_changed_keyway_keeps_the_name_it_started_from() {
    let listed = clutch_of(json!({"bore": "12", "keyways": INNER}));
    assert_eq!(listed, Csk::Csk12P.geometry());
    let changed = clutch_of(json!({"bore": "12", "keyways": INNER, "inner_keyway_depth": 1.2}));
    assert_eq!(changed.designation, Some(Csk::Csk12P));
    assert!(changed.customized());
    let identity = |g: &Geometry| csk::representation(g).identity();
    assert_ne!(identity(&listed), identity(&changed));
}

#[test]
fn keyway_angles_normalize_for_reuse() {
    let turned = |inner: f64, outer: f64| {
        clutch_of(
            json!({"bore": "15", "keyways": BOTH, "inner_keyway_angle": inner,
            "outer_keyway_angle": outer}),
        )
    };
    assert_eq!(turned(-360.0, -180.0), Csk::Csk15Pp.geometry());
    assert_eq!(turned(-1e-20, 540.0), Csk::Csk15Pp.geometry());
    assert!(turned(0.0, 0.0).customized());
}

/// A refused geometry is shown against the field to change.
#[test]
fn a_refused_size_names_its_field() {
    let form = form();
    let both = |field: &str, value: f64| json!({"bore": "12", "keyways": BOTH, field: value});
    let typed = |field: &str, value: f64| json!({"bore": CUSTOM, field: value});
    for (run, field) in [
        (typed("custom_bore", 40.0), "custom_bore"),
        (typed("custom_width", -1.0), "custom_width"),
        (typed("custom_diameter", 1001.0), "custom_diameter"),
        (both("inner_keyway_width", 12.0), "inner_keyway_width"),
        (both("inner_keyway_width", 0.0), "inner_keyway_width"),
        (both("inner_keyway_depth", 0.0), "inner_keyway_depth"),
        (both("inner_keyway_depth", 20.0), "inner_keyway_depth"),
        (both("outer_keyway_depth", 20.0), "outer_keyway_depth"),
        (both("outer_keyway_width", 20.0), "outer_keyway_width"),
        (
            json!({"bore": "15", "keyways": BOTH, "inner_keyway_depth": 8,
            "outer_keyway_depth": 3}),
            "outer_keyway_depth",
        ),
    ] {
        let err = clutch_error(run.clone());
        assert_eq!(err.field, field, "{run}: {}", err.reason);
        let mut shown = run;
        shown["type"] = json!(CLUTCH);
        assert!(form.shows(field, &shown));
    }
    assert!(
        clutch_error(json!({"bore": "12", "keyways": NONE, "closure": "?"}))
            .reason
            .contains("Shielded")
    );
}
