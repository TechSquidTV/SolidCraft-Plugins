//! What the dialog says under its fields: the sizes the standards give this screw.
use crate::screw::{self, HoleKind, Params, ResolvedHead};
use fasteners::{clearance, metric::number};
use serde_json::Value;

/// The hints for the dialog's `values`, by field. A screw that can't be built has one, on
/// the field to change.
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
        Err(err) => vec![(err.field, err.reason)],
    }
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
    use serde_json::json;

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
        // No standard gives a hex head a hex socket.
        let missing = hints(&json!({"head": "Hex head", "drive": "Hex socket"}));
        assert_eq!(missing.len(), 1);
        assert!(missing[0].1.contains("set a key size"), "{missing:?}");
        // A pick changes no size, so a wrong one leaves the hints.
        assert!(hint(json!({"placement": [{"type": "body"}]}), "head").is_some());
    }

    /// The hook ignores a whole reply that names a field the form doesn't have, or a hint
    /// over 1024 bytes.
    #[test]
    fn every_hint_is_on_a_field_the_form_shows() {
        let form = plugin_kit::form::Form::of(include_str!("../plugin.json"), "make-screw");
        for run in form.runs(
            json!({"size": "M6"}),
            &["create", "head", "drive", "hole_type"],
        ) {
            let run = form.opened(&run);
            for (field, hint) in hints(&run) {
                assert!(form.shows(&field, &run), "{field} is hidden: {run}");
                assert!(!hint.is_empty() && hint.len() <= 1024, "{hint}");
            }
        }
    }
}
