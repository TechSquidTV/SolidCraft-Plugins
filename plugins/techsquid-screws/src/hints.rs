//! What the dialog says under its fields: the sizes the standards give this screw.
use crate::screw::{self, HoleKind, Params, ResolvedHead};
use fasteners::{clearance, metric::number};
use plugin_kit::host::{labelled, manifest_labels};
use plugin_kit::FieldError;
use serde_json::{json, Value};

/// The dialog hook: a hint for each field that has one.
pub fn patches(values: &Value) -> Value {
    let patch = |(field, hint)| (field, json!({ "hint": hint }));
    Value::Object(hints(values).into_iter().map(patch).collect())
}

/// The hints for the dialog's `values`, by field. A screw that can't be built has one, on
/// the field to change, or on the choice above it when that field is folded away.
pub fn hints(values: &Value) -> Vec<(String, String)> {
    let mut values = values.clone();
    if let Some(fields) = values.as_object_mut() {
        // Picks change no size, and half-made ones would hide the rest.
        fields.remove("placement");
    }
    match screw::parse(&values) {
        Ok(p) => [
            ("head", head(&p)),
            ("drive", drive(&p)),
            ("hole_type", hole(&p)),
            ("thread_length", thread(&p)),
        ]
        .into_iter()
        .filter_map(|(field, hint)| Some((field.to_string(), hint?)))
        .collect(),
        Err(err) => vec![unfolded(err)],
    }
}

/// SolidCraft doesn't draw the hint of a field in a folded section, where these sizes
/// start. The hint names that field from the one that calls for it.
fn unfolded(err: FieldError) -> (String, String) {
    let shown = match err.field.as_str() {
        "drive_size" => "drive",
        "head_diameter" | "head_height" => "head",
        _ => return (err.field, sentence(&err.reason)),
    };
    let labels = manifest_labels(include_str!("../plugin.json"));
    let hint = labelled(&labels, &err.field, &err.reason);
    (shown.to_string(), hint)
}

/// An error's reason follows its field's name; a hint stands alone.
fn sentence(reason: &str) -> String {
    let mut letters = reason.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

fn head(p: &Params) -> Option<String> {
    let size = match p.resolved.head {
        ResolvedHead::None => return None,
        ResolvedHead::Round { diameter, height }
        | ResolvedHead::Countersunk { diameter, height } => {
            format!("{} mm wide, {} mm tall", number(diameter), number(height))
        }
        ResolvedHead::Hex {
            across_flats,
            height,
        } => format!(
            "{} mm across flats, {} mm tall",
            number(across_flats),
            number(height)
        ),
    };
    Some(match p.standard {
        Some(standard) => format!("{size} ({standard})"),
        None => size,
    })
}

fn drive(p: &Params) -> Option<String> {
    let sized = |size: String, depth: f64| {
        let name = p.drive.label();
        Some(format!("{name}: {size}, {} mm deep", number(depth)))
    };
    if let Some(socket) = p.hex {
        return sized(
            format!("{} mm key", number(socket.across_flats)),
            socket.depth,
        );
    }
    if let Some(recess) = p.recess {
        return sized(format!("T{}", recess.number), recess.depth);
    }
    if let Some(tool) = p.phillips {
        return sized(format!("PH{}", tool.number), tool.depth);
    }
    if let Some(slot) = p.slot {
        return sized(format!("{} mm wide", number(slot.width)), slot.depth);
    }
    // A hole alone cuts no drive, and a rod has no Drive field.
    (p.create.part() && p.head != screw::Head::Rod).then(|| "No drive".to_string())
}

fn hole(p: &Params) -> Option<String> {
    let wide =
        clearance::medium(p.resolved.major?).map(|across| format!("{} mm hole", number(across)));
    let wide = wide.unwrap_or_default();
    Some(match &p.hole.as_ref()?.kind {
        HoleKind::Clearance { .. } => wide,
        HoleKind::Counterbore {
            diameter, depth, ..
        } => format!(
            "{}, {} mm counterbore, {} mm deep",
            wide,
            number(*diameter),
            number(*depth)
        ),
        HoleKind::Countersink { diameter, .. } => {
            format!("{}, {} mm countersink", wide, number(*diameter))
        }
        HoleKind::Tapped { .. } => format!("Tapped {}", p.designation),
    })
}

fn thread(p: &Params) -> Option<String> {
    p.create.part().then(|| match p.thread_length {
        Some(length) => format!("{} mm threaded", number(length)),
        None => "Fully threaded".to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screw::{RECESSED, TAPPED};

    /// The hint under `field` for these values.
    fn hint(values: Value, field: &str) -> Option<String> {
        let mut hints = hints(&values).into_iter();
        hints.find(|(key, _)| key == field).map(|(_, hint)| hint)
    }

    #[test]
    fn a_new_dialog_says_what_an_m3_screw_measures() {
        // ISO 4762 M3: dk 5.5, k 3, s 2.5, t min 1.3.
        let hints = hints(&json!({}));
        let text = |(field, hint): &(String, String)| format!("{field}: {hint}");
        assert_eq!(
            hints.iter().map(text).collect::<Vec<_>>(),
            [
                "head: 5.5 mm wide, 3 mm tall (ISO 4762)",
                "drive: Hex socket: 2.5 mm key, 1.3 mm deep",
                "thread_length: Fully threaded",
            ]
        );
    }

    #[test]
    fn the_hook_replies_with_a_hint_for_each_field() {
        let reply = patches(&json!({"create": "Hole only", "hole_type": "Clearance"}));
        assert_eq!(reply["hole_type"], json!({"hint": "3.4 mm hole"}));
        assert_eq!(reply.as_object().unwrap().len(), 2, "{reply}");
    }

    #[test]
    fn hints_follow_the_head_and_drive() {
        let head = |v| hint(v, "head").unwrap();
        // ISO 4017 M8: s 13, k 5.3. A typed head is no standard's.
        assert_eq!(
            head(json!({"size": "M8", "head": "Hex head"})),
            "13 mm across flats, 5.3 mm tall (ISO 4017)"
        );
        assert_eq!(
            head(json!({"head_diameter": 7, "head_height": 2})),
            "7 mm wide, 2 mm tall"
        );
        let drive = |v| hint(v, "drive");
        assert!(drive(json!({"drive": "Torx"}))
            .unwrap()
            .starts_with("Torx: T10, "));
        assert_eq!(
            drive(json!({"head": "Set screw", "drive": "Torx", "size": "M6"})).unwrap(),
            "Torx: T15, 1.6 mm deep"
        );
        assert_eq!(
            head(json!({"head": "Pan head", "drive": "Torx"})),
            "5.6 mm wide, 2.4 mm tall (ISO 14583)"
        );
        assert!(drive(json!({"head": "Pan head"}))
            .unwrap()
            .starts_with("Phillips: PH1, "));
        assert!(drive(json!({"drive": "Slotted"}))
            .unwrap()
            .starts_with("Slotted: 0.8 mm wide"));
        assert_eq!(drive(json!({"head": "Hex head"})).unwrap(), "No drive");
        let rod = json!({"head": "Threaded rod", "length": 30});
        assert_eq!(drive(rod.clone()), None);
        assert_eq!(hint(rod, "head"), None);
    }

    #[test]
    fn hints_follow_the_hole_and_the_length() {
        let hole = |kind: &str| {
            hint(
                json!({"create": "Hole only", "hole_type": kind}),
                "hole_type",
            )
        };
        // ISO 273 M3, normal fit: 3.4.
        assert_eq!(hole("Clearance").unwrap(), "3.4 mm hole");
        assert_eq!(
            hole(RECESSED).unwrap(),
            "3.4 mm hole, 6.5 mm counterbore, 3 mm deep"
        );
        assert_eq!(hole(TAPPED).unwrap(), "Tapped M3");
        assert_eq!(hint(json!({}), "hole_type"), None);
        // ISO 4762 M3: b 18, once the screw is long enough for a plain shank.
        assert_eq!(
            hint(json!({"length": 30}), "thread_length").unwrap(),
            "18 mm threaded"
        );
    }

    #[test]
    fn a_screw_that_cannot_be_built_says_what_to_change() {
        for (run, field, start) in [
            // No standard gives a hex head a hex socket, or an M2 a button head.
            (
                json!({"head": "Hex head", "drive": "Hex socket"}),
                "drive",
                "Drive size: a hex head has no standard hex socket",
            ),
            (
                json!({"size": "M2", "head": "Button head"}),
                "head",
                "Custom head ",
            ),
            (
                json!({"head": "Countersunk", "length": 1}),
                "length",
                "A countersunk screw",
            ),
        ] {
            let hints = hints(&run);
            assert_eq!(hints.len(), 1);
            assert_eq!(hints[0].0, field, "{hints:?}");
            assert!(hints[0].1.starts_with(start), "{hints:?}");
        }
        // A pick changes no size, so a wrong one leaves the hints.
        assert!(hint(json!({"placement": [{"type": "body"}]}), "head").is_some());
    }

    /// SolidCraft ignores a whole reply that names a field the form doesn't have or has a
    /// hint over 1024 bytes, and doesn't draw one on a hidden or folded field.
    #[test]
    fn every_hint_is_on_a_field_the_form_draws() {
        let form = plugin_kit::form::Form::of(include_str!("../plugin.json"), "make-screw");
        let mut folded = false;
        let mut drawn = vec![];
        for key in screw::FIELD_ORDER {
            let field = &form.schema()["properties"][key];
            if field.get("x-solidcraft-section").is_some() {
                folded = field["x-solidcraft-section-open"] == false;
            }
            if !folded {
                drawn.push(key);
            }
        }
        assert!(drawn.contains(&"drive") && !drawn.contains(&"drive_size"));
        for size in ["M2", "M6"] {
            let base = json!({"size": size});
            for run in form.runs(base, &["create", "head", "drive", "hole_type"]) {
                let run = form.opened(&run);
                for (field, hint) in hints(&run) {
                    assert!(form.shows(&field, &run), "{field} is hidden: {run}");
                    assert!(drawn.contains(&field.as_str()), "{field} is folded: {run}");
                    assert!(!hint.is_empty() && hint.len() <= 1024, "{hint}");
                }
            }
        }
    }
}
