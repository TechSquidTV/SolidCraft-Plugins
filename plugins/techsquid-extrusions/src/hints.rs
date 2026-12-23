//! What the dialogs say under their fields: the sizes of this rail and what is cut in it,
//! and the part a slot nut is.
use crate::rail::{self, Params};
use crate::tnut;
use extrusions::machining::{self, FACES};
use plugin_kit::hint::{self, Hint};
use plugin_kit::place;
use serde_json::{json, Value};

/// The dialog hook of a rail: a hint for each field that has one.
pub fn rail_patches(values: &Value) -> Value {
    hint::patches(rail_hints(values))
}

/// The dialog hook of a slot nut.
pub fn nut_patches(values: &Value) -> Value {
    hint::patches(nut_hints(values))
}

/// The hints for the rail dialog's `values`, by field. A rail that can't be built has one,
/// on the field to change.
pub fn rail_hints(values: &Value) -> Vec<Hint> {
    let mut values = hint::unpicked(values);
    if values["mode"] == "Sketch driven" {
        // This mode has no rail without a line, and which line changes no hint.
        values[place::FIELD] = json!([{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}]);
    }
    match rail::parse(&values) {
        Ok(p) => hint::said([
            ("size", Some(section(&p))),
            ("end_taps", taps(&p)),
            ("hole_positions", holes(&p)),
        ]),
        Err(err) => vec![refusal(err)],
    }
}

/// The hints for the slot nut dialog's `values`, by field.
pub fn nut_hints(values: &Value) -> Vec<Hint> {
    match tnut::parse(&hint::unpicked(values)) {
        Ok(p) => {
            let length = p.nut.length;
            let size = format!("MISUMI {}, {length} mm long", tnut::part(&p));
            hint::said([("size", Some(size))])
        }
        Err(err) => vec![refusal(err)],
    }
}

/// Neither form has a folded section.
fn refusal(err: plugin_kit::FieldError) -> Hint {
    hint::refusal(err, None, include_str!("../plugin.json"))
}

fn section(p: &Params) -> String {
    let (width, height) = (p.grid.width(), p.grid.height());
    format!("{width} mm wide, {height} mm tall")
}

fn taps(p: &Params) -> Option<String> {
    let ends = usize::from(p.taps.start()) + usize::from(p.taps.end());
    let bores = match ends * p.grid.centres().len() {
        0 => return None,
        1 => "1 bore".to_string(),
        bores => format!("{bores} bores"),
    };
    Some(format!(
        "{}, {} mm deep, in {bores}",
        machining::TAP_THREAD,
        machining::TAP_DEPTH
    ))
}

/// How many holes each face gets. A face with two slots gets one in each.
fn holes(p: &Params) -> Option<String> {
    let on = |face| {
        let positions = p.holes.iter().filter(|(f, _)| *f == face).count();
        let holes = positions * machining::cross_holes(&p.slot, &p.grid, face).len();
        let plural = if holes == 1 { "" } else { "s" };
        (holes > 0).then(|| format!("{holes} hole{plural} on {}", face.name()))
    };
    let faces: Vec<String> = FACES.into_iter().filter_map(on).collect();
    (!faces.is_empty()).then(|| faces.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use plugin_kit::form::Form;

    fn on(hints: Vec<Hint>, field: &str) -> Option<String> {
        let mut hints = hints.into_iter();
        hints.find(|(key, _)| key == field).map(|(_, hint)| hint)
    }

    #[test]
    fn a_new_dialog_says_the_section_and_the_part() {
        assert_eq!(
            rail_patches(&json!({})),
            json!({"size": {"hint": "20 mm wide, 20 mm tall"}})
        );
        assert_eq!(
            nut_patches(&json!({})),
            json!({"size": {"hint": "MISUMI HNTT5-5, 10 mm long"}})
        );
        let post = json!({"type": "Post-assembly", "size": "M4"});
        assert_eq!(
            on(nut_hints(&post), "size").unwrap(),
            "MISUMI HNTP5-4, 17 mm long"
        );
    }

    #[test]
    fn rail_hints_follow_the_taps_and_holes_in_either_mode() {
        for mode in ["Fixed length", "Sketch driven"] {
            let hint = |mut v: Value, field| {
                v["mode"] = json!(mode);
                on(rail_hints(&v), field)
            };
            let size = json!({"size": "2040"});
            assert_eq!(hint(size, "size").unwrap(), "20 mm wide, 40 mm tall");
            assert_eq!(
                hint(json!({"end_taps": "Start"}), "end_taps").unwrap(),
                "M5, 12 mm deep, in 1 bore"
            );
            assert_eq!(
                hint(json!({"size": "2040", "end_taps": "Both"}), "end_taps").unwrap(),
                "M5, 12 mm deep, in 4 bores"
            );
            assert_eq!(hint(json!({}), "end_taps"), None);
            // The 40 mm side of a 2040 has two slots.
            let holes = |text: &str| {
                let v = json!({"size": "2040", "screw_holes": true, "hole_positions": text});
                hint(v, "hole_positions").unwrap()
            };
            assert_eq!(holes("10"), "1 hole on +Y");
            assert_eq!(holes("10, 290, +X 50"), "2 holes on +Y, 2 holes on +X");
            assert_eq!(holes(""), "Type the distances in mm, such as 10, 290");
            assert!(holes("2").starts_with("2 is too close to an end"));
        }
    }

    #[test]
    fn a_rail_that_cannot_be_built_says_what_to_change() {
        for (run, field, start) in [
            (
                json!({"slot": "V-slot", "size": "4040"}),
                "size",
                "A V-slot comes as",
            ),
            (json!({"length": 0}), "length", "Must be more than 0"),
            (
                json!({"length": 20, "end_taps": "Both"}),
                "end_taps",
                "A tap is 12 mm deep",
            ),
            (
                json!({"size": "4040", "end_taps": "Both", "thread_modeled": true}),
                "thread_modeled",
                "This rail has 8 bores to tap",
            ),
        ] {
            let hints = rail_hints(&run);
            assert_eq!(hints.len(), 1, "{hints:?}");
            assert_eq!(hints[0].0, field, "{hints:?}");
            assert!(hints[0].1.starts_with(start), "{hints:?}");
        }
        // A pick changes no size, so a wrong one leaves the hints.
        let picked = json!({"placement": [{"type": "body"}]});
        assert!(on(rail_hints(&picked), "size").is_some());
        assert!(on(nut_hints(&picked), "size").is_some());
    }

    #[test]
    fn every_hint_is_on_a_field_the_form_draws() {
        let rail = Form::of(include_str!("../plugin.json"), "make-extrusion");
        let keys = ["mode", "slot", "size", "end_taps"];
        for base in [
            json!({}),
            json!({"thread_modeled": true}),
            json!({"screw_holes": true, "hole_positions": "10, +X 50"}),
            json!({"screw_holes": true}),
        ] {
            rail.check_hints(&rail::FIELD_ORDER, &rail.runs(base, &keys), rail_hints);
        }
        let nut = Form::of(include_str!("../plugin.json"), "make-t-nut");
        let runs = nut.runs(json!({}), &["type", "size", "slot", "along"]);
        nut.check_hints(&tnut::FIELD_ORDER, &runs, nut_hints);
    }
}
