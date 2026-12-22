//! Static forms for the Bearings plugin. The host renders one form per entry.

use bearings::{csk, Closure, Envelope, Size};
use serde_json::{json, Map, Value};

/// The order of the fields of a form that shows them as declared. The two searches have
/// no conditions, and the host sorts their fields by key: `match_*`, `narrow_by_*`, then
/// `placement`.
pub(super) fn field_order(entry: &str) -> &'static [&'static str] {
    match entry {
        "make-bearing" => &["size", "closure", "placement"],
        "make-csk" => &[
            "size",
            "closure",
            "placement",
            "custom_bore",
            "custom_diameter",
            "custom_width",
            "inner_keyway",
            "inner_keyway_width",
            "inner_keyway_depth",
            "inner_keyway_angle",
            "outer_keyway",
            "outer_keyway_width",
            "outer_keyway_depth",
            "outer_keyway_angle",
        ],
        _ => &[],
    }
}

pub(super) fn entries() -> [Value; 4] {
    let radial_sizes = Size::ALL
        .iter()
        .map(|size| size_option(size.label(), size.envelope()))
        .collect::<Vec<_>>();
    let starting_presets = std::iter::once(json!({
        "const": "From scratch", "title": "From scratch — Dust covers by default"
    }))
        .chain(csk::ALL.into_iter().map(|preset| json!({
            "const": preset.designation(),
            "title": format!("{} — {} · {} mm", preset.designation(), preset.closure().label(), preset.dimensions())
        })))
        .collect::<Vec<_>>();

    let radial_closure = json!({
        "title": "Closure", "type": "string", "default": "Shielded",
        "oneOf": Closure::ALL.map(|closure| json!({
            "const": closure.label(),
            "title": if closure == Closure::Open { "Open (626 only)" } else { closure.label() }
        }))
    });
    // Only the 626 comes open. A run that names no size is a 608.
    let mut closure_by_size = radial_closure.clone();
    closure_by_size["oneOf"] = Closure::ALL
        .map(|closure| match closure {
            Closure::Open => json!({
                "const": closure.label(), "x-solidcraft-when": {"field": "size", "eq": "626"}
            }),
            _ => json!({"const": closure.label()}),
        })
        .into_iter()
        .collect();
    let csk_closures = csk::Closure::ALL.map(csk::Closure::label);
    let search_keyway = |title| {
        json!({
            "title": title, "type": "string", "default": "Any",
            "oneOf": [
                {"const": "Any"},
                {"const": "Enabled", "title": "Present"},
                {"const": "None", "title": "Absent"}
            ]
        })
    };

    let mut radial_search = dimensions("match", "Leave blank to match any value.");
    radial_search.insert("narrow_by_closure".into(), radial_closure.clone());
    let mut csk_search = dimensions("match", "Leave blank to match any value.");
    csk_search.extend([
        (
            "narrow_by_closure".into(),
            choice("Closure", std::iter::once("Any").chain(csk_closures)),
        ),
        (
            "narrow_by_inner_keyway".into(),
            search_keyway("Inner keyway"),
        ),
        (
            "narrow_by_outer_keyway".into(),
            search_keyway("Outer keyway"),
        ),
    ]);
    let mut configure = dimensions(
        "custom",
        "Leave blank to use the preset. From scratch requires all three dimensions.",
    );
    configure.extend([
        (
            "size".into(),
            json!({
                "title": "Starting preset", "type": "string", "default": "CSK12P",
                "oneOf": starting_presets
            }),
        ),
        ("closure".into(), inherited_choice("Closure", csk_closures)),
    ]);
    configure["closure"]["description"] =
        json!("Use the starting preset’s closure or choose an override. Overrides keep the current dimensions. From scratch uses dust covers by default.");
    for (key, title, angle) in [("inner", "Inner", 0), ("outer", "Outer", 180)] {
        let key = format!("{key}_keyway");
        let title = format!("{title} keyway");
        let mut mode = inherited_choice(&title, ["Enabled", "None"]);
        mode["description"] =
            json!("Use the starting preset’s keyway or choose an override. None removes it.");
        configure.insert(key.clone(), mode);
        // The sizes of a keyway show while the clutch has one: the preset's or an added one.
        let without: Vec<_> = std::iter::once("From scratch")
            .chain(csk::ALL.into_iter().filter_map(|preset| {
                let (inner, outer) = preset.keyways();
                let keyway = if angle == 0 { inner } else { outer };
                keyway.is_none().then(|| preset.designation())
            }))
            .collect();
        let shown = json!({"not": {"any": [
            {"field": key, "eq": "None"},
            {"all": [
                {"not": {"field": key, "eq": "Enabled"}},
                {"field": "size", "in": without}
            ]}
        ]}});
        configure.insert(
            format!("{key}_angle"),
            json!({
                "title": format!("{title} angle"), "type": "number", "unit": "deg",
                "description": format!("Counterclockwise from local +Y viewed from +Z. A new keyway starts at {angle}°."),
                "x-solidcraft-visible-when": shown
            }),
        );
        for axis in ["depth", "width"] {
            configure.insert(
                format!("{key}_{axis}"),
                json!({
                    "title": format!("{title} {axis}"), "type": "number", "unit": "mm",
                    "exclusiveMinimum": 0,
                    "description": "Leave blank to use the preset. A new keyway needs both width and depth.",
                    "x-solidcraft-visible-when": shown
                }),
            );
        }
    }

    configure["custom_bore"]["x-solidcraft-section"] = json!("Dimensions");
    configure["inner_keyway"]["x-solidcraft-section"] = json!("Keyways");
    configure["inner_keyway"]["x-solidcraft-section-open"] = json!(false);

    [
        entry(
            "make-bearing",
            "Bearing",
            [
                ("size".into(), size_field("608", radial_sizes)),
                ("closure".into(), closure_by_size),
            ]
            .into_iter()
            .collect(),
        ),
        entry("make-csk", "CSK clutch", configure),
        entry(
            "make-bearing-by-dimensions",
            "Bearing by dimensions",
            radial_search,
        ),
        entry(
            "make-csk-by-dimensions",
            "CSK clutch by dimensions",
            csk_search,
        ),
    ]
}

fn entry(name: &str, title: &str, mut fields: Map<String, Value>) -> Value {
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
    let mut schema = json!({
        "type": "object", "additionalProperties": true, "properties": fields,
        "x-solidcraft-icon": format!("icons/{name}.svg")
    });
    if !field_order(name).is_empty() {
        schema["x-solidcraft-field-order"] = json!("declared");
        schema["x-solidcraft-sections"] = json!("collapsible");
    }
    json!({
        "name": name, "effect": "edit",
        "slots": [{"kind": "menu", "name": title}],
        "input_schema": schema
    })
}

fn dimensions(prefix: &str, tip: &str) -> Map<String, Value> {
    [
        ("bore", "Bore"),
        ("diameter", "Outside diameter"),
        ("width", "Width"),
    ]
    .into_iter()
    .map(|(key, title)| {
        (
            format!("{prefix}_{key}"),
            json!({
                "title": title, "type": "number", "unit": "mm", "description": tip,
                "exclusiveMinimum": 0, "maximum": plugin_kit::input::MAX_LENGTH_MM
            }),
        )
    })
    .collect()
}

fn size_option(designation: &str, envelope: Envelope) -> Value {
    json!({"const": designation, "title": format!("{designation} — {envelope} mm")})
}

fn size_field(default: &str, options: Vec<Value>) -> Value {
    json!({"title": "Size", "type": "string", "default": default, "oneOf": options})
}

fn choice<'a>(title: &str, options: impl IntoIterator<Item = &'a str>) -> Value {
    let options = options.into_iter().collect::<Vec<_>>();
    json!({"title": title, "type": "string", "default": options.first(), "enum": options})
}

fn inherited_choice<'a>(title: &str, overrides: impl IntoIterator<Item = &'a str>) -> Value {
    let options = std::iter::once(json!({"const": "Preset", "title": "Use starting preset"}))
        .chain(overrides.into_iter().map(|name| json!({"const": name})))
        .collect::<Vec<_>>();
    json!({"title": title, "type": "string", "default": "Preset", "oneOf": options})
}
