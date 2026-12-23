//! What the dialog says under its fields: the sizes of this nut and its pocket.
use crate::nut::{self, Params};
use fasteners::{clearance, designation, metric::number};
use parts::identity::ProductKind;
use plugin_kit::hint::{self, Hint};
use serde_json::Value;

/// The dialog hook: a hint for each field that has one.
pub fn patches(values: &Value) -> Value {
    hint::patches(hints(values))
}

/// The hints for the dialog's `values`, by field. A nut that can't be built has one, on
/// the field to change, or on the size when that field is folded away.
pub fn hints(values: &Value) -> Vec<Hint> {
    match nut::parse(&hint::unpicked(values)) {
        Ok(p) => hint::said([("size", Some(size(&p))), ("pocket_adjust", pocket(&p))]),
        Err(err) => {
            // Custom sizes starts folded.
            let custom = matches!(err.field.as_str(), "custom_width" | "custom_thickness");
            let shown = custom.then(|| designation::size_field(values));
            vec![hint::refusal(err, shown, include_str!("../plugin.json"))]
        }
    }
}

fn size(p: &Params) -> String {
    let size = format!(
        "{} mm across flats, {} mm tall",
        number(p.across_flats),
        number(p.height)
    );
    match p.product.kind {
        ProductKind::Custom => size,
        _ => format!("{size} ({})", p.product.basis),
    }
}

fn pocket(p: &Params) -> Option<String> {
    let pocket = p.pocket.as_ref()?;
    Some(format!(
        "{} mm pocket, {} mm deep, {} mm bolt hole",
        number(pocket.across_flats),
        number(pocket.depth),
        number(clearance::medium(p.major)?)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The hint under `field` for these values.
    fn hint(values: Value, field: &str) -> Option<String> {
        let mut hints = hints(&values).into_iter();
        hints.find(|(key, _)| key == field).map(|(_, hint)| hint)
    }

    #[test]
    fn a_new_dialog_says_what_an_m3_nut_measures() {
        // ISO 4032 M3: s 5.5, m 2.4.
        assert_eq!(
            patches(&json!({})),
            json!({"size": {"hint": "5.5 mm across flats, 2.4 mm tall (ISO 4032)"}})
        );
    }

    #[test]
    fn hints_follow_the_style_the_size_and_the_pocket() {
        let size = |v| hint(v, "size").unwrap();
        // DIN 985 M5: s 8, h 5.
        let lock = json!({"style": nut::NYLON_INSERT, "size": "M5"});
        assert_eq!(size(lock), "8 mm across flats, 5 mm tall (DIN 985)");
        // A typed width or pitch is no standard's.
        let wide = json!({"custom_width": 6});
        assert_eq!(size(wide), "6 mm across flats, 2.4 mm tall");
        let fine = json!({"size": "Custom", "typed_size": "M8x1"});
        assert_eq!(size(fine), "13 mm across flats, 6.8 mm tall");
        // ISO 273 M3, medium: 3.4. The gap is on both sides.
        let cut = json!({"create": "Nut and pocket"});
        let hole = "2.4 mm deep, 3.4 mm bolt hole";
        assert_eq!(
            hint(cut, "pocket_adjust").unwrap(),
            format!("5.9 mm pocket, {hole}")
        );
        let tight = json!({"create": "Pocket only", "pocket_adjust": 0.05});
        assert_eq!(
            hint(tight, "pocket_adjust").unwrap(),
            format!("5.6 mm pocket, {hole}")
        );
    }

    #[test]
    fn a_nut_that_cannot_be_built_says_what_to_change() {
        for (run, field, start) in [
            (
                json!({"size": "Custom", "typed_size": "M7"}),
                "typed_size",
                "Custom width: this size has no ISO 4032 nut",
            ),
            (
                json!({"size": "M6", "custom_width": 6}),
                "size",
                "Custom width: must be wider",
            ),
            (
                json!({"create": "Pocket only", "pocket_adjust": 2}),
                "pocket_adjust",
                "Must be between",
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
        let form = plugin_kit::form::Form::of(include_str!("../plugin.json"), "make-nut");
        for typed in ["M5", "M7", "none"] {
            let base = json!({"typed_size": typed});
            let runs = form.runs(base, &["style", "size", "create"]);
            form.check_hints(&nut::FIELD_ORDER, &runs, hints);
        }
    }
}
