//! The Bearing form, generated from the listed parts: each choice is offered only while a
//! part with it exists beside the choices above it.

use bearings::csk;
use serde_json::{json, Map, Value};
use techsquid_bearings::clutch::{self, BOTH, CUSTOM, INNER, KEYWAYS, NONE, OUTER};
use techsquid_bearings::{result_rows, BALL, CLUTCH, DEFAULT_BORE};

pub(super) const FIELD_ORDER: [&str; 17] = [
    "type",
    "bore",
    "custom_bore",
    "custom_diameter",
    "custom_width",
    "diameter",
    "keyways",
    "closure",
    "placement",
    "inner_keyway_width",
    "inner_keyway_depth",
    "inner_keyway_angle",
    "outer_keyway_width",
    "outer_keyway_depth",
    "outer_keyway_angle",
    "result",
    "result_width",
];

/// A listed part, as the form's choices name it.
#[derive(Clone, Copy, PartialEq)]
struct Listed {
    kind: &'static str,
    bore: f64,
    diameter: f64,
    keyways: &'static str,
    closure: &'static str,
}

fn all() -> Vec<Listed> {
    let balls = bearings::ALL.into_iter().map(|b| Listed {
        kind: BALL,
        bore: b.dimensions().bore,
        diameter: b.dimensions().diameter,
        keyways: NONE,
        closure: b.closure().label(),
    });
    let clutches = csk::ALL.into_iter().map(|c| Listed {
        kind: CLUTCH,
        bore: c.dimensions().bore,
        diameter: c.dimensions().diameter,
        keyways: clutch::keyways_label(&c.geometry()),
        closure: clutch::closure_label(c.closure()),
    });
    balls.chain(clutches).collect()
}

/// Sizes in ascending order, each once.
fn sizes(values: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut values: Vec<f64> = values.collect();
    values.sort_by(f64::total_cmp);
    values.dedup();
    values
}

fn is(field: &str, value: &str) -> Value {
    json!({"field": field, "eq": value})
}

fn one_of(field: &str, values: &[String]) -> Value {
    json!({"field": field, "in": values})
}

/// The bores of the listed parts that `keep` takes, as the Bore field names them.
fn bores(parts: &[Listed], keep: impl Fn(&Listed) -> bool) -> Vec<String> {
    let kept = parts.iter().filter(|p| keep(p)).map(|p| p.bore);
    sizes(kept).iter().map(f64::to_string).collect()
}

/// When a part of either type has what `keep` asks for.
fn when(parts: &[Listed], keep: impl Fn(&Listed) -> bool) -> Value {
    let any: Vec<_> = [BALL, CLUTCH]
        .into_iter()
        .filter_map(|kind| {
            let bores = bores(parts, |p| p.kind == kind && keep(p));
            (!bores.is_empty()).then(|| json!({"all": [is("type", kind), one_of("bore", &bores)]}))
        })
        .collect();
    json!({"any": any})
}

fn bore(parts: &[Listed]) -> Value {
    let mut options: Vec<Value> = sizes(parts.iter().map(|p| p.bore))
        .into_iter()
        .map(|bore| {
            let mut option = json!({"const": bore.to_string(), "title": format!("{bore} mm")});
            let comes = |kind| parts.iter().any(|p| p.kind == kind && p.bore == bore);
            for (kind, other) in [(BALL, CLUTCH), (CLUTCH, BALL)] {
                if !comes(other) {
                    option["x-solidcraft-when"] = is("type", kind);
                }
            }
            option
        })
        .collect();
    options.push(json!({
        "const": CUSTOM, "title": "Custom…", "x-solidcraft-when": is("type", CLUTCH)
    }));
    json!({"title": "Bore", "type": "string", "default": DEFAULT_BORE, "oneOf": options})
}

fn diameter(parts: &[Listed]) -> Value {
    let options: Vec<Value> = sizes(parts.iter().map(|p| p.diameter))
        .into_iter()
        .map(|diameter| {
            json!({
                "const": diameter.to_string(), "title": format!("{diameter} mm"),
                "x-solidcraft-when": when(parts, |p| p.diameter == diameter)
            })
        })
        .collect();
    let smallest = |kind: &str, bore: f64| {
        let same = parts.iter().filter(|p| p.kind == kind && p.bore == bore);
        same.map(|p| p.diameter).fold(f64::INFINITY, f64::min)
    };
    let default = smallest(BALL, DEFAULT_BORE.parse().expect("a bore"));
    // Each bore starts at its smallest outside diameter.
    let mut rules = vec![];
    for kind in [BALL, CLUTCH] {
        for bore in sizes(parts.iter().filter(|p| p.kind == kind).map(|p| p.bore)) {
            let value = smallest(kind, bore);
            if value != default {
                rules.push(json!({
                    "when": {"all": [is("type", kind), is("bore", &bore.to_string())]},
                    "value": value.to_string()
                }));
            }
        }
    }
    json!({
        "title": "Outside diameter", "type": "string", "default": default.to_string(),
        "oneOf": options, "x-solidcraft-defaults": rules,
        "x-solidcraft-visible-when": {"not": is("bore", CUSTOM)}
    })
}

fn keyways() -> Value {
    let options = KEYWAYS.map(|keyways| match keyways {
        OUTER => json!({"const": keyways, "x-solidcraft-when": is("bore", CUSTOM)}),
        _ => json!({"const": keyways}),
    });
    json!({
        "title": "Keyways", "type": "string", "default": NONE, "oneOf": options,
        "x-solidcraft-visible-when": is("type", CLUTCH)
    })
}

/// Ball bearings differ by bore alone and clutches by bore and keyways. Typed sizes take any
/// closure a clutch has.
fn closure(parts: &[Listed]) -> Value {
    let balls = bearings::Closure::ALL.map(|c| c.label());
    let clutches = csk::Closure::ALL.map(clutch::closure_label);
    let mut labels = balls.to_vec();
    labels.extend(clutches.iter().filter(|c| !balls.contains(c)));
    let options: Vec<Value> = labels
        .into_iter()
        .map(|label| {
            let offered = |p: &Listed| p.closure == label;
            if parts.iter().all(|p| {
                let same = |q: &&Listed| (q.kind, q.bore, q.keyways) == (p.kind, p.bore, p.keyways);
                parts.iter().filter(same).any(offered)
            }) {
                return json!({"const": label});
            }
            let mut any = vec![];
            let balls = bores(parts, |p| p.kind == BALL && offered(p));
            if !balls.is_empty() {
                any.push(json!({"all": [is("type", BALL), one_of("bore", &balls)]}));
            }
            if clutches.contains(&label) {
                any.push(is("bore", CUSTOM));
                for keyways in [NONE, INNER, BOTH] {
                    let bores = bores(parts, |p| {
                        p.kind == CLUTCH && p.keyways == keyways && offered(p)
                    });
                    if !bores.is_empty() {
                        any.push(json!({"all": [is("type", CLUTCH), is("keyways", keyways),
                            one_of("bore", &bores)]}));
                    }
                }
            }
            json!({"const": label, "x-solidcraft-when": {"any": any}})
        })
        .collect();
    json!({"title": "Closure", "type": "string", "default": options[0]["const"], "oneOf": options})
}

/// A keyway's width, depth and angle, starting at the listed clutch's.
fn keyway_sizes(name: &str) -> Map<String, Value> {
    let (alone, other) = if name == "inner" {
        (INNER, OUTER)
    } else {
        (OUTER, INNER)
    };
    let of = |clutch: csk::Csk| {
        let (inner, outer) = clutch.keyways();
        if name == "inner" {
            inner
        } else {
            outer
        }
    };
    let start = of(clutch::CUSTOM_START).expect("the custom clutch starts with both keyways");
    ["width", "depth", "angle"]
        .into_iter()
        .map(|size| {
            let default = clutch::keyway_size(start, size);
            let rules: Vec<Value> = csk::ALL
                .into_iter()
                .filter(|c| c.closure() == csk::Closure::DustCovers)
                .filter_map(|c| {
                    let value = clutch::keyway_size(of(c)?, size);
                    let when = json!({"all": [is("bore", &c.dimensions().bore.to_string()),
                        is("keyways", clutch::keyways_label(&c.geometry()))]});
                    (value != default).then(|| json!({"when": when, "value": value}))
                })
                .collect();
            let mut field = json!({
                "title": format!("{}{}", size[..1].to_uppercase(), &size[1..]),
                "type": "number", "default": default,
                "x-solidcraft-visible-when":
                    {"all": [is("type", CLUTCH), {"field": "keyways", "in": [alone, BOTH]}]}
            });
            if size == "angle" {
                field["unit"] = json!("deg");
                field["description"] = json!("Counterclockwise from +Y, seen from +Z.");
            } else {
                field["unit"] = json!("mm");
                field["exclusiveMinimum"] = json!(0);
            }
            if size == "width" {
                let heading = if other == OUTER {
                    "Inner keyway"
                } else {
                    "Outer keyway"
                };
                field["x-solidcraft-section"] = json!(heading);
                field["x-solidcraft-section-open"] = json!(false);
            }
            if !rules.is_empty() {
                field["x-solidcraft-defaults"] = json!(rules);
            }
            (format!("{name}_keyway_{size}"), field)
        })
        .collect()
}

pub(super) fn entries() -> [Value; 1] {
    let parts = all();
    let start = clutch::CUSTOM_START.dimensions();
    let mut fields = Map::new();
    let types = [BALL, CLUTCH];
    fields.insert(
        "type".into(),
        json!({"title": "Type", "type": "string", "default": BALL, "enum": types}),
    );
    fields.insert("bore".into(), bore(&parts));
    fields.insert("diameter".into(), diameter(&parts));
    fields.insert("keyways".into(), keyways());
    fields.insert("closure".into(), closure(&parts));
    for (key, title, default) in [
        ("custom_bore", "Bore size", start.bore),
        ("custom_diameter", "Outside diameter", start.diameter),
        ("custom_width", "Width", start.width),
    ] {
        fields.insert(
            key.into(),
            json!({
                "title": title, "type": "number", "unit": "mm", "default": default,
                "exclusiveMinimum": 0, "maximum": plugin_kit::input::MAX_LENGTH_MM,
                "x-solidcraft-visible-when": is("bore", CUSTOM)
            }),
        );
    }
    fields.extend(keyway_sizes("inner"));
    fields.extend(keyway_sizes("outer"));
    fields.insert(
        "placement".into(),
        json!({
            "title": "Placement",
            "description": "Pick sketch points, circles or circle interiors. With none selected, place one at the origin.",
            "type": "array", "maxItems": 32,
            "x-solidcraft-selection": {
                "accept": ["profile", "sketch_point", "sketch_curve"], "version": 1
            }
        }),
    );
    let untouched = techsquid_bearings::parse(&json!({})).expect("the untouched form is a part");
    let [name, width] = result_rows(&untouched.part);
    // Never editable: the plugin's dialog hook writes both. The empty heading draws a line.
    fields.insert(
        "result".into(),
        json!({
            "title": "Part", "type": "string", "default": name,
            "description": "The part these choices make. It fills itself in, and a program leaves it out.",
            "x-solidcraft-enabled-when": {"any": []}, "x-solidcraft-section": ""
        }),
    );
    fields.insert(
        "result_width".into(),
        json!({
            "title": "Width", "type": "string", "default": width,
            "description": "The part's width. It fills itself in, and a program leaves it out.",
            "x-solidcraft-enabled-when": {"any": []},
            "x-solidcraft-visible-when": {"not": is("bore", CUSTOM)}
        }),
    );
    [json!({
        "name": "make-bearing", "effect": "edit", "dialog_hook": true,
        "slots": [{"kind": "menu", "name": "Bearing"}],
        "input_schema": {
            "type": "object", "additionalProperties": true, "properties": fields,
            "x-solidcraft-field-order": "declared", "x-solidcraft-sections": "collapsible",
            "x-solidcraft-icon": "icons/make-bearing.svg"
        }
    })]
}
