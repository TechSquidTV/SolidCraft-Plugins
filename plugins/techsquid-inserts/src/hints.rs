//! What the dialog says under its fields: the sizes of this insert, its hole and the wall
//! the hole needs.
use crate::insert::{self, HoleCut, HoleShape, Params};
use fasteners::metric::number;
use plugin_kit::hint::{self, Hint};
use serde_json::Value;

/// The dialog hook: a hint for each field that has one.
pub fn patches(values: &Value) -> Value {
    hint::patches(hints(values))
}

/// The hints for the dialog's `values`, by field. An insert that can't be built has one,
/// on the field to change, or on Size when that field is folded away.
pub fn hints(values: &Value) -> Vec<Hint> {
    match insert::parse(&hint::unpicked(values)) {
        Ok(p) => {
            let hole = p.cut.as_ref().map(hole);
            // JLC3DP's holes are its own, so their fields are hidden.
            let (own, adjusted) = match p.jlc {
                Some(_) => (hole, None),
                None => (None, hole),
            };
            // CNC Kitchen gives the wall for the heat-set hole, not the glue-in one.
            let glued = |cut: &HoleCut| matches!(cut.shape, HoleShape::Stepped { .. });
            let wall = p.cut.filter(|cut| !glued(cut)).and(p.wall).map(|wall| {
                let around = if own.is_some() { "it" } else { "the hole" };
                format!("Leave {} mm of wall around {around}", number(wall))
            });
            let create: Vec<String> = own.into_iter().chain(wall).collect();
            hint::said([
                ("size", Some(size(&p))),
                ("create", (!create.is_empty()).then(|| create.join(". "))),
                ("hole_adjust", adjusted),
            ])
        }
        Err(err) => {
            // Custom sizes starts folded.
            let shown = err.field.starts_with("custom_").then_some("size");
            vec![hint::refusal(err, shown, include_str!("../plugin.json"))]
        }
    }
}

fn size(p: &Params) -> String {
    format!(
        "{} mm wide, {} mm long",
        number(p.diameter),
        number(p.length)
    )
}

fn hole(cut: &HoleCut) -> String {
    let shape = match cut.shape {
        HoleShape::Straight { diameter } => format!("{} mm hole", number(diameter)),
        HoleShape::Stepped { d1, d2, d3, .. } => {
            let [d1, d2, d3] = [d1, d2, d3].map(number);
            format!("{d1}, {d2} and {d3} mm steps")
        }
        HoleShape::Counterbored { diameter, step } => format!(
            "{} mm hole, {} mm counterbore",
            number(diameter),
            number(step.diameter)
        ),
    };
    match cut.depth {
        Some(depth) => format!("{shape}, {} mm deep", number(depth)),
        None => format!("{shape}, right through"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jlc;
    use serde_json::json;

    /// The hint under `field` for these values.
    fn hint(values: Value, field: &str) -> Option<String> {
        let mut hints = hints(&values).into_iter();
        hints.find(|(key, _)| key == field).map(|(_, hint)| hint)
    }

    #[test]
    fn a_new_dialog_says_what_an_m3_insert_and_its_hole_measure() {
        // CNC Kitchen M3 x 5.7: D1 4.6, D2 4, W 1.6, and a blind hole 1 mm deeper.
        assert_eq!(
            patches(&json!({})),
            json!({
                "size": {"hint": "4.6 mm wide, 5.7 mm long"},
                "create": {"hint": "Leave 1.6 mm of wall around the hole"},
                "hole_adjust": {"hint": "4 mm hole, 6.7 mm deep"},
            })
        );
        let alone = hints(&json!({"create": "Insert only"}));
        assert_eq!(alone.len(), 1, "{alone:?}");
    }

    #[test]
    fn hints_follow_the_hole() {
        let hole = |v| hint(v, "hole_adjust").unwrap();
        assert_eq!(
            hole(json!({"hole_adjust": 0.1, "hole_depth": "Through"})),
            "4.1 mm hole, right through"
        );
        assert_eq!(
            hole(json!({"hole_type": insert::STEPPED})),
            "4.6, 4.4 and 4 mm steps, 6.7 mm deep"
        );
        // The wall is given for the heat-set hole of the listed diameter.
        assert_eq!(hint(json!({"hole_type": insert::STEPPED}), "create"), None);
        assert_eq!(hint(json!({"custom_diameter": 5}), "create"), None);
    }

    #[test]
    fn a_jlc3dp_insert_says_its_hole_under_create() {
        for insert in &jlc::ALL {
            let v = json!({"supplier": insert::JLC3DP, "size": insert.part});
            let hint = hint(v, "create").unwrap();
            assert!(
                hint.starts_with(&format!("{} mm hole, ", number(insert.hole))),
                "{hint}"
            );
            let depth = number(insert.total_depth());
            let end = format!("{depth} mm deep. Leave 3 mm of wall around it");
            assert!(hint.ends_with(&end), "{hint}");
            let bore = insert.counterbore.map(|step| number(step.diameter));
            assert_eq!(hint.contains("counterbore"), bore.is_some(), "{hint}");
        }
    }

    #[test]
    fn an_insert_that_cannot_be_built_says_what_to_change() {
        for (run, field, start) in [
            (
                json!({"custom_diameter": 3}),
                "size",
                "Custom diameter: the insert is 3 mm across",
            ),
            (
                json!({"hole_adjust": 0.8}),
                "hole_adjust",
                "The hole would be 4.80 mm",
            ),
            (
                json!({"size": "M2 × 3", "hole_type": insert::STEPPED}),
                "hole_type",
                "M2 × 3 has no glue-in hole",
            ),
        ] {
            let hints = hints(&run);
            assert_eq!(hints.len(), 1, "{hints:?}");
            assert_eq!(hints[0].0, field, "{hints:?}");
            assert!(hints[0].1.starts_with(start), "{hints:?}");
        }
        // A pick changes no size, so a wrong one leaves the hints.
        assert!(hint(json!({"placement": [{"type": "body"}]}), "size").is_some());
    }

    #[test]
    fn every_hint_is_on_a_field_the_form_draws() {
        let form = plugin_kit::form::Form::of(include_str!("../plugin.json"), "make-insert");
        for base in [
            json!({}),
            json!({"custom_diameter": 2}),
            json!({"custom_thread": "M9"}),
        ] {
            let runs = form.runs(base, &["supplier", "size", "create", "hole_type"]);
            form.check_hints(&insert::FIELD_ORDER, &runs, hints);
        }
    }
}
