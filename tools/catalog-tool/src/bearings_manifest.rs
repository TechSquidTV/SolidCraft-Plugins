//! Static forms for the Bearings plugin. The host renders one form per entry.

use bearings::{csk, Closure, Envelope, Size};
use serde_json::{json, Map, Value};

/// The order of a form's fields: how to choose the part, then the fields of each way.
pub(super) fn field_order(entry: &str) -> &'static [&'static str] {
    match entry {
        "make-bearing" => &[
            "find_by",
            "size",
            "match_bore",
            "match_diameter",
            "match_width",
            "closure",
            "placement",
        ],
        "make-csk" => &[
            "start_from",
            "size",
            "match_bore",
            "match_diameter",
            "match_width",
            "narrow_by_closure",
            "narrow_by_inner_keyway",
            "narrow_by_outer_keyway",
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

pub(super) fn entries() -> [Value; 2] {
    let radial_sizes = Size::ALL
        .iter()
        .map(|size| size_option(size.label(), size.envelope()))
        .collect::<Vec<_>>();
    let starting_presets: Vec<_> = csk::ALL.into_iter().map(|preset| json!({
        "const": preset.designation(),
        "title": format!("{} — {} · {} mm", preset.designation(), preset.closure().label(), preset.dimensions())
    })).collect();

    // Only the 626 comes open. A run that names no size is a 608, and a search may find
    // the 626 by its dimensions.
    let radial_closure = json!({
        "title": "Closure", "type": "string", "default": "Shielded",
        "oneOf": Closure::ALL.map(|closure| match closure {
            Closure::Open => json!({
                "const": closure.label(), "title": "Open (626 only)",
                "x-solidcraft-when": {"any": [
                    {"field": "find_by", "eq": "Dimensions"}, {"field": "size", "eq": "626"}
                ]}
            }),
            _ => json!({"const": closure.label()}),
        })
    });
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

    let mut radial = dimensions("match", SEARCH_TIP);
    show(&mut radial, unless("find_by", &["Size"]));
    let mut size = size_field("608", radial_sizes);
    size["x-solidcraft-visible-when"] = unless("find_by", &["Dimensions"]);
    radial.extend([
        ("find_by".into(), choice("Find by", ["Size", "Dimensions"])),
        ("size".into(), size),
        ("closure".into(), radial_closure),
    ]);

    let mut clutch = dimensions("match", SEARCH_TIP);
    clutch.extend([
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
    show(
        &mut clutch,
        unless("start_from", &["Listed clutch", "From scratch"]),
    );
    let mut configure = dimensions(
        "custom",
        "Leave blank to use the preset. From scratch requires all three dimensions.",
    );
    configure.extend([
        (
            "size".into(),
            json!({
                "title": "Starting preset", "type": "string", "default": "CSK12P",
                "oneOf": starting_presets,
                "x-solidcraft-visible-when":
                    unless("start_from", &["Dimensions", "From scratch"])
            }),
        ),
        ("closure".into(), inherited_choice("Closure", csk_closures)),
    ]);
    configure["closure"]["x-solidcraft-defaults"] = from_scratch("Dust covers");
    configure["closure"]["description"] =
        json!("Use the starting preset’s closure or choose an override. Overrides keep the current dimensions. From scratch uses dust covers by default.");
    for (key, title, angle) in [("inner", "Inner", 0), ("outer", "Outer", 180)] {
        let key = format!("{key}_keyway");
        let title = format!("{title} keyway");
        let mut mode = inherited_choice(&title, ["Enabled", "None"]);
        mode["description"] =
            json!("Use the starting preset’s keyway or choose an override. None removes it.");
        mode["x-solidcraft-defaults"] = from_scratch("None");
        configure.insert(key.clone(), mode);
        // The sizes of a keyway show while the clutch has one: the preset's or an added one.
        let without: Vec<_> = csk::ALL
            .into_iter()
            .filter_map(|preset| {
                let (inner, outer) = preset.keyways();
                let keyway = if angle == 0 { inner } else { outer };
                keyway.is_none().then(|| preset.designation())
            })
            .collect();
        let shown = json!({"not": {"any": [
            {"field": "start_from", "eq": "Dimensions"},
            {"field": key, "eq": "None"},
            {"all": [
                {"not": {"field": key, "eq": "Enabled"}},
                {"any": [
                    {"field": "start_from", "eq": "From scratch"},
                    {"field": "size", "in": without}
                ]}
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

    show(&mut configure, unless("start_from", &["Dimensions"]));
    configure.insert(
        "start_from".into(),
        choice(
            "Start from",
            ["Listed clutch", "Dimensions", "From scratch"],
        ),
    );
    configure["custom_bore"]["x-solidcraft-section"] = json!("Dimensions");
    configure["inner_keyway"]["x-solidcraft-section"] = json!("Keyways");
    configure["inner_keyway"]["x-solidcraft-section-open"] = json!(false);

    clutch.extend(configure);
    [
        entry("make-bearing", "Bearing", radial),
        entry("make-csk", "CSK clutch", clutch),
    ]
}

const SEARCH_TIP: &str = "Enter at least one dimension. Leave blank to match any value.";

/// Shown unless `field` is one of `values`.
fn unless(field: &str, values: &[&str]) -> Value {
    json!({"not": {"field": field, "in": values}})
}

/// Sets when `fields` are shown, for those with no condition of their own.
fn show(fields: &mut Map<String, Value>, when: Value) {
    for field in fields.values_mut().filter_map(Value::as_object_mut) {
        field
            .entry("x-solidcraft-visible-when")
            .or_insert_with(|| when.clone());
    }
}

/// What `Use starting preset` means with no preset.
fn from_scratch(value: &str) -> Value {
    json!([{"when": {"field": "start_from", "eq": "From scratch"}, "value": value}])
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
    let schema = json!({
        "type": "object", "additionalProperties": true, "properties": fields,
        "x-solidcraft-field-order": "declared", "x-solidcraft-sections": "collapsible",
        "x-solidcraft-icon": format!("icons/{name}.svg")
    });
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
