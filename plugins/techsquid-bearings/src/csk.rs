//! CSK workflow: select a reference by designation or dimensions, or define custom geometry.
use bearings::csk::{self, Closure, Geometry, Keyway};
use bearings::EnvelopeMatch;
use plugin_kit::{input, place, FieldError, Runner};
use serde_json::{json, Value};

const DEFAULT_PRESET: &str = "CSK12P";
const LISTED: &str = "Listed clutch";
const DIMENSIONS: &str = "Dimensions";
const FROM_SCRATCH: &str = "From scratch";

pub struct Params {
    pub geometry: Geometry,
    place: place::PlaceInput,
}

pub fn parse(v: &Value) -> Result<Params, FieldError> {
    input::workflow_fields(v, crate::MANIFEST, "make-csk")?;
    let start = input::choice(v, "start_from", LISTED)?;
    if start == DIMENSIONS {
        return by_dimensions(v);
    }
    if ![LISTED, FROM_SCRATCH].contains(&start) {
        return Err(FieldError::new(
            "start_from",
            "choose Listed clutch, Dimensions or From scratch",
        ));
    }
    for fields in [&crate::MATCH, &NARROW] {
        crate::unused(v, fields, "set Start from to Dimensions to use this")?;
    }
    let mut geometry = if start == FROM_SCRATCH {
        Geometry {
            designation: None,
            closure: Closure::DustCovers,
            bore: required_length(v, "custom_bore")?,
            diameter: required_length(v, "custom_diameter")?,
            width: required_length(v, "custom_width")?,
            inner_keyway: None,
            outer_keyway: None,
        }
    } else {
        let size = input::choice(v, "size", DEFAULT_PRESET)?;
        let mut geometry = csk::ALL
            .into_iter()
            .find(|c| c.designation() == size)
            .ok_or_else(|| FieldError::new("size", "choose a listed CSK designation"))?
            .geometry();
        for (field, dimension) in [
            ("custom_bore", &mut geometry.bore),
            ("custom_diameter", &mut geometry.diameter),
            ("custom_width", &mut geometry.width),
        ] {
            if let Some(value) = crate::optional_length(v, field)? {
                *dimension = value;
            }
        }
        geometry
    };
    geometry.closure = closure_choice(v, "closure", "Preset")?.unwrap_or(geometry.closure);
    for (prefix, key) in [
        ("inner", &mut geometry.inner_keyway),
        ("outer", &mut geometry.outer_keyway),
    ] {
        let field = format!("{prefix}_keyway");
        let enabled = keyway_choice(v, &field, "Preset")?;
        let width_field = format!("{field}_width");
        let depth_field = format!("{field}_depth");
        let width = input::optional_length(v, &width_field)?;
        let depth = input::optional_length(v, &depth_field)?;
        let angle_field = format!("{field}_angle");
        let angle = match v.get(&angle_field) {
            None | Some(Value::Null) => None,
            Some(value) => Some(
                value
                    .as_f64()
                    .filter(|a| a.is_finite())
                    .ok_or_else(|| {
                        FieldError::new(&angle_field, "must be a finite number of degrees")
                    })?
                    .rem_euclid(360.0),
            ),
        };
        // A tiny negative angle rounds up to exactly 360, and -0 prints as a different name.
        let angle = angle.map(|a| if a == 0.0 || a >= 360.0 { 0.0 } else { a });
        *key = if enabled.unwrap_or(key.is_some()) {
            Some(Keyway {
                angle_degrees: angle
                    .or(key.map(|k| k.angle_degrees))
                    .unwrap_or(if prefix == "inner" { 0.0 } else { 180.0 }),
                width: width.or(key.map(|k| k.width)).ok_or_else(|| {
                    FieldError::new(&width_field, "enter a width for the added keyway")
                })?,
                depth: depth.or(key.map(|k| k.depth)).ok_or_else(|| {
                    FieldError::new(&depth_field, "enter a depth for the added keyway")
                })?,
            })
        } else {
            if width.is_some() || depth.is_some() || angle.is_some() {
                return Err(FieldError::new(
                    &field,
                    "enable this keyway to specify its dimensions or angle",
                ));
            }
            None
        };
    }
    geometry.validate().map_err(|e| {
        let field = match e.part {
            csk::Part::Bore => "custom_bore",
            csk::Part::Diameter => "custom_diameter",
            csk::Part::Width => "custom_width",
            csk::Part::InnerKeyway => "inner_keyway",
            csk::Part::OuterKeyway => "outer_keyway",
        };
        FieldError::new(field, e.reason)
    })?;
    finish(v, geometry)
}

fn finish(v: &Value, geometry: Geometry) -> Result<Params, FieldError> {
    parts::catalog::validate_selection(
        v,
        crate::provider::REVISION,
        &csk::representation(&geometry),
    )
    .map_err(|e| FieldError::new(e.field, e.reason))?;
    Ok(Params {
        geometry,
        place: place::parse_input(v)?,
    })
}

/// What narrows a search beside its dimensions.
const NARROW: [&str; 3] = [
    "narrow_by_closure",
    "narrow_by_inner_keyway",
    "narrow_by_outer_keyway",
];

fn by_dimensions(v: &Value) -> Result<Params, FieldError> {
    let closure = closure_choice(v, NARROW[0], "Any")?;
    let inner = keyway_choice(v, NARROW[1], "Any")?;
    let outer = keyway_choice(v, NARROW[2], "Any")?;
    let candidates = csk::ALL.into_iter().filter(|c| {
        let g = c.geometry();
        closure.is_none_or(|value| value == g.closure)
            && inner.is_none_or(|enabled| enabled == g.inner_keyway.is_some())
            && outer.is_none_or(|enabled| enabled == g.outer_keyway.is_some())
    });
    let (field, selection) =
        crate::match_dimensions(v, candidates, |c| (c.designation(), c.dimensions()))?;
    match selection {
        EnvelopeMatch::One(preset) => finish(v, preset.geometry()),
        EnvelopeMatch::None => Err(FieldError::new(field,
            "no CSK preset matches these dimensions, closure and keyways. Set Start from to From scratch for an unlisted clutch")),
        EnvelopeMatch::Ambiguous(reason) => Err(FieldError::new(field,
            format!("{reason}. You can also narrow the search by Closure, Inner keyway or Outer keyway"))),
    }
}

fn closure_choice(v: &Value, field: &str, default: &str) -> Result<Option<Closure>, FieldError> {
    let value = input::choice(v, field, default)?;
    if value == default {
        return Ok(None);
    }
    Closure::ALL
        .into_iter()
        .find(|closure| closure.label() == value)
        .map(Some)
        .ok_or_else(|| FieldError::new(field, "choose a listed closure style"))
}

fn keyway_choice(v: &Value, field: &str, default: &str) -> Result<Option<bool>, FieldError> {
    match input::choice(v, field, default)? {
        value if value == default => Ok(None),
        "Enabled" => Ok(Some(true)),
        "None" => Ok(Some(false)),
        _ => Err(FieldError::new(field, "choose a listed keyway option")),
    }
}

fn required_length(v: &Value, field: &str) -> Result<f64, FieldError> {
    crate::optional_length(v, field)?
        .ok_or_else(|| FieldError::new(field, "enter a dimension when starting from scratch"))
}

#[cfg(target_arch = "wasm32")]
pub(super) fn describe(p: &Params) -> String {
    let designation = p
        .geometry
        .designation
        .map_or("Custom", csk::Csk::designation);
    format!("CSK clutch {designation}")
}

pub fn make(r: &mut impl Runner, p: &Params) -> Result<Value, String> {
    crate::place_part(
        r,
        &p.place,
        json!({"specification":p.geometry}),
        |library| csk::ensure(&p.geometry, library, crate::PLUGIN),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_preset_is_valid_and_explicit_defaults_reuse() {
        for preset in csk::ALL {
            let geometry = parse(&json!({"size":preset.designation()}))
                .unwrap()
                .geometry;
            assert_eq!(geometry, preset.geometry());
            assert!(!geometry.customized());
            let explicit = parse(
                &json!({"size":preset.designation(), "custom_bore":geometry.bore,
                "custom_diameter":geometry.diameter, "custom_width":geometry.width,
                "closure":geometry.closure.label()}),
            )
            .unwrap()
            .geometry;
            assert_eq!(
                csk::representation(&geometry).identity(),
                csk::representation(&explicit).identity()
            );
        }
    }
    fn by_dimensions(mut params: Value) -> Result<Params, FieldError> {
        params["start_from"] = json!(DIMENSIONS);
        parse(&params)
    }

    #[test]
    fn every_designation_can_be_selected_by_partial_dimensions_and_mounting() {
        for c in csk::ALL {
            let expected = c.geometry();
            let closure = expected.closure.label();
            let choice = |key: Option<Keyway>| if key.is_some() { "Enabled" } else { "None" };
            let selected = by_dimensions(json!({
                "match_bore":expected.bore, "narrow_by_closure":closure,
                "narrow_by_inner_keyway":choice(expected.inner_keyway),
                "narrow_by_outer_keyway":choice(expected.outer_keyway)
            }))
            .unwrap();
            assert_eq!(selected.geometry, expected, "{}", c.designation());
        }
    }

    #[test]
    fn a_dimension_search_explains_missing_ambiguous_and_unlisted_inputs() {
        for (params, field, reasons) in [
            (json!({}), "match_bore", vec!["enter at least one"]),
            (json!({"match_width":1001}), "match_width", vec!["1000 mm"]),
            (json!({"match_width":"11"}), "match_width", vec!["number"]),
            (
                json!({"match_bore":15,"match_width":11}),
                "match_bore",
                vec!["CSK15 (", "CSK15P (", "CSK15PP (", "Outer keyway"],
            ),
            (
                json!({"match_diameter":47,"narrow_by_outer_keyway":"Enabled"}),
                "match_diameter",
                vec!["CSK20PP (", "CSK20PP-2RS (", "width"],
            ),
            (
                json!({"match_bore":10,"narrow_by_closure":"Lip seals"}),
                "match_bore",
                vec!["no CSK preset", "From scratch"],
            ),
        ] {
            let err = by_dimensions(params).err().unwrap();
            assert_eq!(err.field, field);
            for reason in reasons {
                assert!(err.reason.contains(reason), "{}", err.reason);
            }
        }
    }

    #[test]
    fn search_fields_need_a_search_and_retired_values_are_refused() {
        for params in [
            json!({"size":"By dimensions"}),
            json!({"size":"Custom"}),
            json!({"size":"From scratch"}),
            json!({"start_from":"Custom"}),
            json!({"preset":"CSK15P"}),
        ] {
            assert!(parse(&params).is_err(), "{params}");
        }
        assert!(by_dimensions(json!({"match_bore":15,"match_closure":"Dust covers"})).is_err());
        for (field, value) in [
            ("match_bore", json!(15)),
            ("narrow_by_closure", json!("Any")),
        ] {
            let mut run = json!({"size":"CSK15P"});
            run[field] = value;
            let err = parse(&run).err().unwrap();
            assert_eq!(err.field, field);
            assert!(err.reason.contains("Start from"));
        }
    }

    #[test]
    fn envelope_and_keyway_presence_are_editable() {
        let g = parse(
            &json!({"size":"CSK8P", "custom_bore":8.1, "custom_diameter":23, "custom_width":10,
            "inner_keyway":"None", "outer_keyway":"Enabled", "outer_keyway_width":2,
            "outer_keyway_depth":0.5}),
        )
        .unwrap()
        .geometry;
        assert_eq!([g.bore, g.diameter, g.width], [8.1, 23.0, 10.0]);
        assert!(g.inner_keyway.is_none());
        assert_eq!(
            g.outer_keyway.unwrap(),
            Keyway {
                width: 2.0,
                depth: 0.5,
                angle_degrees: 180.0,
            }
        );
        assert!(g.customized());
        assert_ne!(
            csk::representation(&g).identity(),
            csk::representation(&csk::Csk::Csk8P.geometry()).identity()
        );
    }
    #[test]
    fn custom_requires_dimensions_and_has_no_reference_designation() {
        let g = parse(
            &json!({"start_from":"From scratch", "custom_bore":9, "custom_diameter":25, "custom_width":12,
            "inner_keyway":"Enabled", "inner_keyway_width":3, "inner_keyway_depth":0.7}),
        )
        .unwrap()
        .geometry;
        assert!(g.designation.is_none());
        assert!(g.customized());
        assert_eq!(g.inner_keyway.unwrap().depth, 0.7);
        assert!(g.outer_keyway.is_none());
        let restored: Geometry = serde_json::from_value(serde_json::to_value(&g).unwrap()).unwrap();
        assert_eq!(g, restored);
    }
    #[test]
    fn closure_overrides_are_custom_geometry_and_do_not_change_width() {
        let g = parse(&json!({"size":"CSK15P", "closure":"Lip seals"}))
            .unwrap()
            .geometry;
        assert_eq!(g.closure, Closure::LipSeals);
        assert_eq!(g.width, 11.0);
        assert!(g.customized());
        assert_ne!(
            csk::representation(&g).identity(),
            csk::representation(&csk::Csk::Csk15P.geometry()).identity()
        );
    }
    /// A refused geometry is shown against the field to change.
    #[test]
    fn a_refused_geometry_names_a_dialog_field() {
        let manifest: Value = serde_json::from_str(include_str!("../plugin.json")).unwrap();
        let entry = manifest["runtime"]["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["name"] == "make-csk")
            .unwrap();
        let fields = entry["input_schema"]["properties"].as_object().unwrap();
        for (v, field) in [
            (json!({"size":"CSK8P", "custom_bore":30}), "custom_bore"),
            (
                json!({"size":"CSK8P", "inner_keyway":"Enabled", "inner_keyway_width":9,
                    "inner_keyway_depth":1}),
                "inner_keyway",
            ),
            (
                json!({"size":"CSK8P", "outer_keyway":"Enabled", "outer_keyway_width":2,
                    "outer_keyway_depth":20}),
                "outer_keyway",
            ),
        ] {
            let err = parse(&v).err().unwrap();
            assert_eq!(err.field, field, "{}", err.reason);
            assert!(fields.contains_key(field));
        }
    }

    #[test]
    fn keyway_angles_normalize_for_reuse() {
        let preset = parse(&json!({"size":"CSK15PP"})).unwrap().geometry;
        let wrapped =
            parse(&json!({"size":"CSK15PP","inner_keyway_angle":-360,"outer_keyway_angle":-180}))
                .unwrap()
                .geometry;
        assert_eq!(preset, wrapped);
        let aligned = parse(&json!({"size":"CSK15PP","outer_keyway_angle":0}))
            .unwrap()
            .geometry;
        assert!(aligned.customized());
        assert_ne!(
            csk::representation(&preset).identity(),
            csk::representation(&aligned).identity()
        );
        assert!(parse(&json!({"size":"CSK15","inner_keyway_angle":90})).is_err());
    }
    #[test]
    fn invalid_geometry_and_purchasing_fields_are_rejected_before_host_edits() {
        for value in [
            json!({"start_from":"From scratch"}),
            json!({"start_from":"From scratch","custom_bore":9,"custom_diameter":25}),
            json!({"size":"CSK12P","inner_keyway_depth":0}),
            json!({"size":"CSK12P","inner_keyway_width":12}),
            json!({"size":"CSK12P","inner_keyway_depth":20}),
            json!({"size":"CSK12P","outer_keyway_depth":1}),
            json!({"size":"CSK12P","outer_keyway":"Enabled","outer_keyway_depth":1}),
            json!({"size":"CSK12P","inner_keyway":"None","inner_keyway_depth":1}),
            json!({"size":"CSK12P","inner_keyway":"invalid"}),
            json!({"size":"CSK15PP","inner_keyway_depth":8,"outer_keyway_depth":3}),
            json!({"size":"CSK12P","custom_bore":32}),
            json!({"size":"CSK12P","custom_width":-1}),
            json!({"size":"CSK12P","custom_diameter":1001}),
            json!({"size":"CSK12P","part_number":"CL-12"}),
            json!({"size":"CSK12P","purchase_supplier":"Seller"}),
            json!({"size":"CSK50"}),
            json!({"size":"CSK12P","closure":"invalid"}),
            json!({"size":"CSK12PP","inner_keyway_depth":7,"outer_keyway_depth":2.5}),
        ] {
            assert!(parse(&value).is_err(), "{value}");
        }
    }

    /// Two unlike values of a field a form hides.
    fn values(key: &str) -> Vec<Value> {
        let texts = |a: &str, b: &str| vec![json!(a), json!(b)];
        match key {
            "size" => texts("CSK15", "CSK20PP"),
            "closure" | "narrow_by_closure" => texts("Lip seals", "Single lip seal"),
            _ if key.ends_with("keyway") => texts("Enabled", "None"),
            _ if key.ends_with("angle") => vec![json!(10.0), json!(20.0)],
            _ => vec![json!(1.5), json!(2.0)],
        }
    }

    #[test]
    fn the_dialog_shows_the_fields_of_one_way_to_start() {
        let form = plugin_kit::form::Form::of(crate::MANIFEST, "make-csk");
        let shown = |start: &str| {
            let run = form.opened(&json!({"start_from": start}));
            [
                "size",
                "match_bore",
                "narrow_by_closure",
                "custom_bore",
                "closure",
                "inner_keyway",
            ]
            .map(|key| form.shows(key, &run))
        };
        assert_eq!(shown(LISTED), [true, false, false, true, true, true]);
        assert_eq!(shown(DIMENSIONS), [false, true, true, false, false, false]);
        assert_eq!(shown(FROM_SCRATCH), [false, false, false, true, true, true]);

        let made = |v: &Value| parse(v).map(|p| p.geometry);
        let search = json!({"start_from": DIMENSIONS, "match_bore": 15, "match_width": 11});
        let scratch = json!({"start_from": FROM_SCRATCH, "custom_bore": 15,
            "custom_diameter": 35, "custom_width": 11});
        let mut runs = form.runs(
            search,
            &[
                "narrow_by_closure",
                "narrow_by_inner_keyway",
                "narrow_by_outer_keyway",
            ],
        );
        runs.extend(form.runs(scratch.clone(), &["closure"]));
        runs.extend(form.runs(json!({"start_from": LISTED}), &["closure"]));
        assert_eq!(form.check(&runs, values, made).hidden.len(), 19);

        // With no preset to use, the dialog says what a clutch from scratch starts with.
        let opened = form.opened(&scratch);
        assert_eq!(opened["closure"], "Dust covers");
        assert_eq!(opened["inner_keyway"], "None");
        assert_eq!(made(&opened).unwrap(), made(&scratch).unwrap());
    }

    /// A keyway's sizes show while the clutch has that keyway, so choosing None is enough
    /// to remove one.
    #[test]
    fn the_dialog_shows_the_sizes_of_a_keyway_the_clutch_has() {
        let form = plugin_kit::form::Form::of(crate::MANIFEST, "make-csk");
        assert!(form.schema().get("required").is_none());
        let envelope = json!({"custom_bore": 15, "custom_diameter": 35, "custom_width": 11});
        // One preset of each kind; the loop below has them all.
        let mut runs = vec![];
        for size in ["CSK15", "CSK15P", "CSK15PP"] {
            let preset = json!({"size": size});
            runs.extend(form.runs(preset, &["inner_keyway", "outer_keyway"]));
        }
        runs.extend(
            form.runs(envelope, &["inner_keyway", "outer_keyway"])
                .into_iter()
                .map(|mut run| {
                    run["start_from"] = json!(FROM_SCRATCH);
                    run
                }),
        );
        let seen = form.check(&runs, values, |v| parse(v).map(|p| p.geometry));
        let sizes = |key: &&String| key.contains("_keyway_");
        assert_eq!(seen.hidden.iter().filter(sizes).count(), 6, "{seen:?}");
        assert!(seen.withheld.is_empty());
        for preset in csk::ALL {
            let run = json!({"size": preset.designation()});
            let geometry = preset.geometry();
            for (key, keyway) in [
                ("inner_keyway", geometry.inner_keyway),
                ("outer_keyway", geometry.outer_keyway),
            ] {
                let width = format!("{key}_width");
                assert_eq!(form.shows(&width, &run), keyway.is_some(), "{run} {key}");
                let mut bare = run.clone();
                bare[key] = json!("None");
                assert!(parse(&form.opened(&bare)).is_ok(), "{bare}");
            }
        }
    }
}
