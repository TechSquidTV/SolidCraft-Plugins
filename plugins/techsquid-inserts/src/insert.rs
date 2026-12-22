//! Heat-set insert parameters. Sizes are millimetres.
//!
//! Size picks a catalog row: its diameter, its length and the screw in its bore. Each
//! custom field replaces one of those and leaves the others on the row. The face end
//! sits on a sketch point and the tip runs into the part. Nothing selected puts the
//! face on the origin.
//!
//! Supplier picks the catalog. JLC3DP installs eight inserts in holes it specifies, so
//! with that supplier the size is the whole choice.

use fasteners::metric;
pub use plugin_kit::create::Create;
use plugin_kit::create::Words;
use plugin_kit::input::{self, FieldError};
use plugin_kit::place::{self, PlaceInput};
use serde_json::Value;

use crate::catalog::{self, Row};
use crate::{jlc, knurl};

/// What a run makes. The hole is what most people want, so it is in the default.
pub const CREATE: Words = Words {
    part_only: "Insert only",
    both: "Hole and insert",
    cut_only: "Hole only",
    default: Create::Both,
    part: "insert",
    cut: "hole",
    cuts: "holes",
    make: "drill",
    made: "drilled",
};

/// Who makes and installs the insert. The first is what a run without the field gets.
pub const CNC_KITCHEN: &str = "CNC Kitchen";
pub const JLC3DP: &str = "JLC3DP";

/// The dialog's order. `catalog-tool` writes the manifest's fields in it, because the
/// host shows a form with conditional fields in the order it declares them.
pub const FIELD_ORDER: [&str; 11] = [
    "supplier",
    "size",
    "create",
    "placement",
    "hole_type",
    "hole_depth",
    "hole_adjust",
    "thread_modeled",
    "custom_diameter",
    "custom_length",
    "custom_thread",
];

/// The fields a JLC3DP insert has no choice in.
pub const CNC_KITCHEN_ONLY: [&str; 6] = [
    "hole_type",
    "hole_depth",
    "hole_adjust",
    "custom_diameter",
    "custom_length",
    "custom_thread",
];

pub const STRAIGHT: &str = "Heat-set (straight)";
pub const STEPPED: &str = "Glue-in (stepped)";

/// The hole in the part. Diameters already carry the adjustment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HoleShape {
    /// The plastic hole D2 of a heat-set insert.
    Straight { diameter: f64 },
    /// The resin hole: `d1` to `l1`, `d2` to `l2`, then `d3`.
    Stepped {
        d1: f64,
        d2: f64,
        d3: f64,
        l1: f64,
        l2: f64,
    },
    /// A JLC3DP hole for a flanged insert. The cut's depth includes the counterbore.
    Counterbored {
        diameter: f64,
        step: jlc::Counterbore,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoleCut {
    pub shape: HoleShape,
    /// Depth from the surface. `None` drills through.
    pub depth: Option<f64>,
}

/// The widest change to the hole diameter, either way.
pub const MAX_ADJUST: f64 = 1.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Params {
    /// The JLC3DP type, when that is the supplier.
    pub jlc: Option<&'static jlc::Insert>,
    /// The catalog row the dialog chose, or JLC3DP's name for the type.
    pub size: &'static str,
    /// A physical dimension or thread was explicitly overridden.
    pub custom: bool,
    pub thread: String,
    pub length: f64,
    pub diameter: f64,
    pub modeled: bool,
    /// Basic major diameter, so the knurl root stays outside the thread.
    pub major: f64,
    /// A bore diameter when the host has no name for this thread.
    pub plain_bore: Option<f64>,
    /// The plastic hole and the wall beside it, when the diameter is the row's.
    pub hole: Option<f64>,
    pub wall: Option<f64>,
    /// The plastic hole for this diameter, before any adjustment. The insert's pilot is
    /// no wider. A typed diameter keeps the row's interference.
    pub press_hole: f64,
    pub create: Create,
    /// The hole to drill in the part. Empty when only the insert is made.
    pub cut: Option<HoleCut>,
    pub place: PlaceInput,
}

pub fn parse(v: &Value) -> Result<Params, FieldError> {
    input::workflow_fields(v, include_str!("../plugin.json"), "make-insert")?;
    match input::choice(v, "supplier", CNC_KITCHEN)? {
        CNC_KITCHEN => {}
        JLC3DP => return parse_jlc(v),
        other => {
            return Err(FieldError::new(
                "supplier",
                format!("must be {CNC_KITCHEN} or {JLC3DP}, not {other}"),
            ))
        }
    }
    let row = size(v)?;
    let custom_length = input::optional_length(v, "custom_length")?;
    let custom_diameter = input::optional_length(v, "custom_diameter")?;
    let length = custom_length.unwrap_or(row.length);
    let diameter = custom_diameter.unwrap_or(row.diameter);
    input::check_length("custom_length", length)?;
    input::check_length("custom_diameter", diameter)?;
    let custom_thread = input::optional_text(v, "custom_thread", BAD_THREAD)?;
    let bore = bore(custom_thread, row)?;
    let modeled = input::flag(v, "thread_modeled", bore.plain_bore.is_none())?;
    let place = place::parse_input(v)?;
    if modeled && bore.plain_bore.is_some() {
        return Err(FieldError::new(
            "thread_modeled",
            format!(
                "SolidCraft has no {} tap, so this insert gets a plain bore; turn Modeled thread off for this size",
                bore.thread
            ),
        ));
    }
    let smallest = knurl::min_crest_diameter(bore.major);
    if diameter < smallest {
        return Err(FieldError::new(
            "custom_diameter",
            format!(
                "the insert is {diameter} mm across; its knurl needs at least {smallest:.2} mm to stay outside the {} thread; pick the Size for that thread, or set a larger diameter",
                bore.thread
            ),
        ));
    }
    let create = CREATE.parse(v)?;
    let cut = if create.cut() {
        Some(hole_cut(
            v,
            row,
            diameter,
            length,
            custom_diameter.is_some() || custom_length.is_some(),
        )?)
    } else {
        None
    };
    let listed = custom_diameter.is_none();
    let params = Params {
        jlc: None,
        create,
        cut,
        size: row.size,
        custom: custom_length.is_some() || custom_diameter.is_some() || custom_thread.is_some(),
        thread: bore.thread,
        length,
        diameter,
        modeled,
        major: bore.major,
        plain_bore: bore.plain_bore,
        hole: listed.then_some(row.hole),
        wall: listed.then_some(row.wall),
        press_hole: diameter - (row.diameter - row.hole),
        place,
    };
    crate::provider::validate_selection(v, &params)
        .map_err(|e| FieldError::new(e.field, e.reason))?;
    Ok(params)
}

/// A JLC3DP insert: the type decides the insert and its hole.
fn parse_jlc(v: &Value) -> Result<Params, FieldError> {
    for key in CNC_KITCHEN_ONLY {
        if v.get(key).is_some_and(|value| !value.is_null()) {
            return Err(FieldError::new(
                key,
                "JLC3DP installs its own inserts in its own holes, so this can't be changed; leave it out, or set Supplier to CNC Kitchen",
            ));
        }
    }
    let text = input::choice(v, "size", jlc::DEFAULT_PART)?;
    let insert = jlc::find(text).ok_or_else(|| {
        FieldError::new(
            "size",
            if catalog::find_size(text).is_some() {
                format!("{text} is a CNC Kitchen insert, which JLC3DP doesn't install; pick a JLC3DP type such as {}, or set Supplier to CNC Kitchen", jlc::DEFAULT_PART)
            } else {
                format!("must be a JLC3DP type from the list, such as {}, not {text}", jlc::DEFAULT_PART)
            },
        )
    })?;
    let create = CREATE.parse(v)?;
    let shape = match insert.counterbore {
        None => HoleShape::Straight {
            diameter: insert.hole,
        },
        Some(step) => HoleShape::Counterbored {
            diameter: insert.hole,
            step,
        },
    };
    let params = Params {
        jlc: Some(insert),
        size: insert.part,
        custom: false,
        thread: insert.thread.to_string(),
        length: insert.length,
        diameter: insert.diameter,
        modeled: input::flag(v, "thread_modeled", true)?,
        major: insert.major,
        plain_bore: None,
        hole: Some(insert.hole),
        wall: Some(jlc::WALL),
        press_hole: insert.hole,
        create,
        cut: create.cut().then(|| HoleCut {
            shape,
            depth: Some(insert.total_depth()),
        }),
        place: place::parse_input(v)?,
    };
    crate::provider::validate_selection(v, &params)
        .map_err(|e| FieldError::new(e.field, e.reason))?;
    Ok(params)
}

/// The hole for this insert. `custom` is true when the diameter or length was typed.
fn hole_cut(
    v: &Value,
    row: &Row,
    diameter: f64,
    length: f64,
    custom: bool,
) -> Result<HoleCut, FieldError> {
    let adjust = match input::optional_length(v, "hole_adjust")? {
        None => 0.0,
        Some(adjust) if adjust.is_finite() && adjust.abs() <= MAX_ADJUST => adjust,
        Some(_) => {
            return Err(FieldError::new(
                "hole_adjust",
                format!("must be between -{MAX_ADJUST} and {MAX_ADJUST} mm"),
            ))
        }
    };
    let depth = match input::choice(v, "hole_depth", "Blind")? {
        // CNC Kitchen: a blind hole is about 1 mm deeper than the insert.
        "Blind" => Some(length + 1.0),
        "Through" => None,
        other => {
            return Err(FieldError::new(
                "hole_depth",
                format!("must be Blind or Through, not {other}"),
            ))
        }
    };
    let shape = match input::choice(v, "hole_type", STRAIGHT)? {
        STRAIGHT => {
            // A typed diameter keeps the row's interference with the plastic.
            let hole = diameter - (row.diameter - row.hole) + adjust;
            if !(hole > 0.0 && hole < diameter) {
                return Err(FieldError::new(
                    "hole_adjust",
                    format!(
                        "the hole would be {hole:.2} mm for a {diameter} mm insert; it has to stay narrower than the insert"
                    ),
                ));
            }
            HoleShape::Straight { diameter: hole }
        }
        STEPPED => {
            if custom {
                return Err(FieldError::new(
                    "hole_type",
                    "a glue-in hole uses the catalog size; clear Custom diameter and Custom length, or use Heat-set (straight)",
                ));
            }
            let step = catalog::stepped(row.size).ok_or_else(|| {
                FieldError::new(
                    "hole_type",
                    format!(
                        "{} has no glue-in hole; CNC Kitchen lists them for {}. Pick one of those, or use Heat-set (straight)",
                        row.size,
                        catalog::stepped_sizes()
                    ),
                )
            })?;
            // As for the straight hole: the step the insert presses into stays
            // narrower than the insert.
            let grip = step.d2 + adjust;
            if !(step.d3 + adjust > 0.0 && grip < row.diameter) {
                return Err(FieldError::new(
                    "hole_adjust",
                    format!(
                        "the glue-in hole would be {grip:.2} mm where the insert grips, for a {} mm insert; it has to stay narrower than the insert",
                        row.diameter
                    ),
                ));
            }
            HoleShape::Stepped {
                d1: step.d1 + adjust,
                d2: step.d2 + adjust,
                d3: step.d3 + adjust,
                l1: step.l1,
                l2: step.l2,
            }
        }
        other => {
            return Err(FieldError::new(
                "hole_type",
                format!("must be {STRAIGHT} or {STEPPED}, not {other}"),
            ))
        }
    };
    Ok(HoleCut { shape, depth })
}

fn size(v: &Value) -> Result<&'static Row, FieldError> {
    let text = input::choice(v, "size", catalog::DEFAULT_SIZE)?;
    catalog::find_size(text).ok_or_else(|| {
        FieldError::new(
            "size",
            if jlc::find(text).is_some() {
                format!("{text} is a JLC3DP insert; set Supplier to JLC3DP")
            } else {
                format!("must be a size from the list, such as M3 x 5.7, not {text}")
            },
        )
    })
}

struct Bore {
    thread: String,
    major: f64,
    plain_bore: Option<f64>,
}

impl Bore {
    fn of(row: &Row) -> Self {
        Bore {
            thread: row.thread.to_string(),
            major: row.major,
            plain_bore: row.plain_bore,
        }
    }
}

const BAD_THREAD: &str = "use a size such as M3, M8x1 or 1/4-20";

/// The row's thread, or `custom_thread` when it is filled.
fn bore(text: Option<&str>, row: &Row) -> Result<Bore, FieldError> {
    let Some(text) = text else {
        return Ok(Bore::of(row));
    };
    if let Some(found) = catalog::find_thread(text) {
        return Ok(Bore::of(found));
    }
    let packed: String = text.split_whitespace().collect();
    match metric::parse_metric(&packed) {
        // One spelling for one thread, so `m8X1` and `M8 x 1` are the same product.
        Ok(Some(size)) => Ok(Bore {
            thread: metric::designation(size),
            major: size.major,
            plain_bore: None,
        }),
        Ok(None) => Err(FieldError::new("custom_thread", BAD_THREAD)),
        Err(err) => Err(FieldError::new("custom_thread", err.reason)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_default_is_an_m3_insert() {
        let p = parse(&json!({})).unwrap();
        assert_eq!(p.thread, "M3");
        assert_eq!(p.length, 5.7);
        assert_eq!(p.diameter, 4.6);
        assert_eq!(p.major, 3.0);
        assert!(p.modeled);
        assert!(!parse(&json!({"thread_modeled": false})).unwrap().modeled);
        assert_eq!(p.plain_bore, None);
        assert_eq!(p.size, "M3 × 5.7");
        assert_eq!(p.hole, Some(4.0));
        assert_eq!(p.wall, Some(1.6));
    }

    fn jlc3dp(mut v: Value) -> Result<Params, FieldError> {
        v["supplier"] = json!(JLC3DP);
        parse(&v)
    }

    #[test]
    fn a_jlc3dp_type_decides_the_insert_and_its_hole() {
        for insert in &jlc::ALL {
            let p = jlc3dp(json!({"size": insert.part})).unwrap();
            assert_eq!(p.jlc, Some(insert));
            assert_eq!((p.size, p.thread.as_str()), (insert.part, insert.thread));
            assert_eq!((p.wall, p.custom, p.modeled), (Some(3.0), false, true));
            let cut = p.cut.unwrap();
            assert_eq!(cut.depth, Some(insert.total_depth()));
            assert_eq!(
                cut.shape,
                match insert.counterbore {
                    None => HoleShape::Straight {
                        diameter: insert.hole
                    },
                    Some(step) => HoleShape::Counterbored {
                        diameter: insert.hole,
                        step
                    },
                }
            );
        }
        let p = jlc3dp(json!({"create": "Insert only", "thread_modeled": false})).unwrap();
        assert_eq!((p.size, p.cut, p.modeled), (jlc::DEFAULT_PART, None, false));
        // No supplier is CNC Kitchen, as it was before the field existed.
        assert_eq!(
            parse(&json!({"supplier": CNC_KITCHEN})).unwrap(),
            parse(&json!({})).unwrap()
        );
        assert_eq!(parse(&json!({})).unwrap().jlc, None);
    }

    #[test]
    fn a_jlc3dp_insert_refuses_what_jlc3dp_does_not_offer() {
        for (key, value) in [
            ("hole_type", json!(STRAIGHT)),
            ("hole_depth", json!("Through")),
            ("hole_adjust", json!(0.1)),
            ("custom_diameter", json!(5)),
            ("custom_length", json!(6)),
            ("custom_thread", json!("M3")),
        ] {
            let err = jlc3dp(json!({ key: value })).unwrap_err();
            assert_eq!(err.field, key);
            assert!(err.reason.contains("set Supplier to CNC Kitchen"));
        }
        // A size from the other supplier says which supplier it is.
        let err = jlc3dp(json!({"size": "M3 × 5.7"})).unwrap_err();
        assert_eq!(err.field, "size");
        assert!(err.reason.contains("is a CNC Kitchen insert"), "{err:?}");
        let err = jlc3dp(json!({"size": "M6*7*5"})).unwrap_err();
        assert!(err.reason.contains("such as M3*4*5"), "{err:?}");
        let err = parse(&json!({"size": "M3*4*5"})).unwrap_err();
        assert_eq!(err.field, "size");
        assert!(err.reason.contains("set Supplier to JLC3DP"), "{err:?}");
        let err = parse(&json!({"supplier": "McMaster"})).unwrap_err();
        assert_eq!(err.field, "supplier");
    }

    #[test]
    fn a_size_sets_diameter_length_and_thread_together() {
        let p = parse(&json!({"size": "M5 × 9.5"})).unwrap();
        assert_eq!(p.thread, "M5");
        assert_eq!(p.diameter, 7.1);
        assert_eq!(p.length, 9.5);
        assert_eq!(p.major, 5.0);
        // A plain x and loose spacing find the same row.
        assert_eq!(parse(&json!({"size": "m5 x 9.5"})).unwrap(), p);
        let err = parse(&json!({"size": "M7 × 9"})).unwrap_err();
        assert_eq!(err.field, "size");
    }

    #[test]
    fn the_default_drills_the_catalog_hole_one_millimetre_past_the_insert() {
        let p = parse(&json!({})).unwrap();
        assert_eq!(p.create, Create::Both);
        let cut = p.cut.unwrap();
        assert_eq!(cut.shape, HoleShape::Straight { diameter: 4.0 });
        assert_eq!(cut.depth, Some(6.7));
        let p = parse(&json!({"create": "Insert only"})).unwrap();
        assert_eq!(p.cut, None);
    }

    #[test]
    fn an_adjustment_and_a_through_hole_change_the_cut() {
        let p = parse(&json!({"hole_adjust": 0.1, "hole_depth": "Through"})).unwrap();
        let cut = p.cut.unwrap();
        assert_eq!(cut.depth, None);
        match cut.shape {
            HoleShape::Straight { diameter } => assert!((diameter - 4.1).abs() < 1e-9),
            other => panic!("{other:?}"),
        }
        // A typed diameter keeps the 0.6 mm the row leaves for the plastic.
        let p = parse(&json!({"custom_diameter": 5.0})).unwrap();
        match p.cut.unwrap().shape {
            HoleShape::Straight { diameter } => assert!((diameter - 4.4).abs() < 1e-9),
            other => panic!("{other:?}"),
        }
        let err = parse(&json!({"hole_adjust": 0.7})).unwrap_err();
        assert_eq!(err.field, "hole_adjust");
        let err = parse(&json!({"hole_adjust": 2})).unwrap_err();
        assert_eq!(err.field, "hole_adjust");
    }

    #[test]
    fn a_glue_in_hole_is_the_stepped_row() {
        let p = parse(&json!({"hole_type": STEPPED, "hole_adjust": 0.1})).unwrap();
        let cut = p.cut.unwrap();
        assert_eq!(cut.depth, Some(6.7));
        match cut.shape {
            HoleShape::Stepped { d1, d2, d3, l1, l2 } => {
                assert!((d1 - 4.7).abs() < 1e-9);
                assert!((d2 - 4.5).abs() < 1e-9);
                assert!((d3 - 4.1).abs() < 1e-9);
                assert_eq!((l1, l2), (1.7, 4.2));
            }
            other => panic!("{other:?}"),
        }
        let err = parse(&json!({"hole_type": STEPPED, "size": "M8 × 12.7"})).unwrap_err();
        assert_eq!(err.field, "hole_type");
        assert!(err.reason.contains("M3 × 5.7"), "{}", err.reason);
        let err = parse(&json!({"hole_type": STEPPED, "custom_length": 5})).unwrap_err();
        assert_eq!(err.field, "hole_type");
    }

    #[test]
    fn a_custom_diameter_drops_the_catalog_hole() {
        let p = parse(&json!({"custom_diameter": 5.0})).unwrap();
        assert_eq!(p.hole, None);
        assert_eq!(p.wall, None);
        // The pilot still drops into a hole with the row's interference.
        assert!((p.press_hole - 4.4).abs() < 1e-9);
        assert!((parse(&json!({})).unwrap().press_hole - 4.0).abs() < 1e-9);
    }

    #[test]
    fn diameter_and_length_are_what_was_typed() {
        let p =
            parse(&json!({"custom_diameter": 5.0, "custom_length": 4.0, "custom_thread": "M3"}))
                .unwrap();
        assert_eq!(p.diameter, 5.0);
        assert_eq!(p.length, 4.0);
        assert_eq!(p.thread, "M3");
        assert_eq!(p.major, 3.0);
    }

    #[test]
    fn a_fine_pitch_uses_that_major() {
        let p = parse(&json!({"custom_thread": "M8x1", "custom_diameter": 10.2})).unwrap();
        assert_eq!(p.thread, "M8x1");
        assert_eq!(p.major, 8.0);
    }

    #[test]
    fn a_number_two_insert_has_a_plain_bore() {
        let p = parse(&json!({"size": "#2-56 × 3.2"})).unwrap();
        assert_eq!(p.thread, "#2-56 UNC");
        assert_eq!(p.plain_bore, Some(0.086 * 25.4 - 25.4 / 56.0));
    }

    #[test]
    fn an_unknown_thread_is_refused() {
        for text in ["nope", "5", "#10"] {
            let err = parse(&json!({"custom_thread": text})).unwrap_err();
            assert_eq!(err.field, "custom_thread");
            assert!(err.reason.contains("1/4-20"), "{}", err.reason);
        }
    }

    #[test]
    fn a_metric_thread_has_one_spelling_however_it_is_typed() {
        let thread = |text: &str| {
            parse(&json!({"size": "M10 × 12.7", "custom_thread": text}))
                .unwrap()
                .thread
        };
        for text in ["M8x1", "m8X1.0", "M8 x 1", "M8×1"] {
            assert_eq!(thread(text), "M8x1");
        }
        assert_eq!(thread("M8x1.25"), "M8");
        assert_eq!(thread("M8"), "M8");
    }

    #[test]
    fn every_thread_is_modeled_by_default_but_the_one_solidcraft_has_no_tap_for() {
        for size in catalog::labels() {
            let run = |modeled: Value| parse(&json!({"size": size, "thread_modeled": modeled}));
            assert!(!run(json!(false)).unwrap().modeled);
            if size == "#2-56 × 3.2" {
                let err = run(json!(true)).unwrap_err();
                assert_eq!(err.field, "thread_modeled");
                assert!(err.reason.contains("#2-56 UNC"), "{}", err.reason);
                assert!(!run(Value::Null).unwrap().modeled);
            } else {
                assert!(run(json!(true)).unwrap().modeled);
                assert!(run(Value::Null).unwrap().modeled, "{size}");
            }
        }
        assert!(parse(&json!({"size": "1/4-20 × 12.7", "modeled": true})).is_err());
        let p = parse(&json!({"size": "M3 × 5.7", "thread_modeled": true})).unwrap();
        assert!(p.modeled);
    }

    #[test]
    fn a_glue_in_hole_stays_narrower_than_the_insert() {
        let glue = |adjust: f64| {
            parse(&json!({"hole_type": STEPPED, "create": "Hole only", "hole_adjust": adjust}))
        };
        let err = glue(1.0).unwrap_err();
        assert_eq!(err.field, "hole_adjust");
        assert!(err.reason.contains("narrower"));
        assert_eq!(glue(0.2).unwrap_err().field, "hole_adjust");
        let Some(HoleCut {
            shape: HoleShape::Stepped { d2, .. },
            ..
        }) = glue(0.1).unwrap().cut
        else {
            panic!("a glue-in hole is stepped");
        };
        assert!((d2 - 4.5).abs() < 1e-9);
        assert!(glue(-1.0).is_ok());
    }

    #[test]
    fn a_custom_diameter_keeps_the_knurl_outside_the_thread() {
        let err = parse(&json!({"create": "Insert only", "custom_diameter": 3.1})).unwrap_err();
        assert_eq!(err.field, "custom_diameter");
        assert!(err.reason.contains("M3"));
        assert!(parse(&json!({"create": "Insert only", "custom_diameter": 3.0})).is_err());
        let p = parse(&json!({"create": "Insert only", "custom_diameter": 3.3})).unwrap();
        let shape = knurl::shape(p.length, p.diameter, p.major, p.press_hole);
        assert!(shape.groove * 2.0 > p.major && shape.root * 2.0 > p.major);
        assert!(shape.neck * 2.0 > p.major);
    }

    #[test]
    fn a_diameter_inside_the_thread_is_refused() {
        let err = parse(&json!({"custom_diameter": 2.5})).unwrap_err();
        assert_eq!(err.field, "custom_diameter");
        // A thread typed over a smaller row says what to do about it.
        let err = parse(&json!({"custom_thread": "M5"})).unwrap_err();
        assert_eq!(err.field, "custom_diameter");
        assert!(err.reason.contains("pick the Size"), "{}", err.reason);
    }

    #[test]
    fn the_dialog_offers_and_hides_what_the_insert_allows() {
        let form = plugin_kit::form::Form::of(include_str!("../plugin.json"), "make-insert");
        let runs = form.runs(json!({}), &["supplier", "size", "create", "hole_type"]);
        let values = |key: &str| match key {
            "hole_type" => vec![json!(STEPPED)],
            "hole_depth" => vec![json!("Through")],
            "hole_adjust" => vec![json!(0.1), json!(-0.1)],
            "thread_modeled" => vec![json!(false), json!(true)],
            "custom_diameter" | "custom_length" => vec![json!(9.0), json!(7.0)],
            "custom_thread" => vec![json!("M3"), json!("M4")],
            other => panic!("{other} is hidden but has no values here"),
        };
        // A hole alone has no thread, so only the hole counts.
        let made = |v: &Value| {
            parse(v).map(|p| match p.create.part() {
                true => format!("{p:?}"),
                false => format!("{:?}", p.cut),
            })
        };
        let seen = form.check(&runs, values, made);
        assert_eq!(
            Vec::from_iter(seen.hidden),
            [
                "custom_diameter",
                "custom_length",
                "custom_thread",
                "hole_adjust",
                "hole_depth",
                "hole_type",
                "thread_modeled"
            ]
        );
        let stepped = format!("hole_type: {}", json!(STEPPED));
        assert!(seen.withheld.contains(&stepped), "{:?}", seen.withheld);
        // Modeled thread starts off for the thread the host can't cut, and only there.
        for run in runs.iter().filter(|run| form.allows(run)) {
            // The dialog follows the supplier with a size of its own.
            let mut opened = form.opened(run);
            parse(&opened).unwrap_or_else(|e| panic!("{run}: {e:?}"));
            if opened["thread_modeled"] == false {
                opened["thread_modeled"] = json!(true);
                assert_eq!(parse(&opened).unwrap_err().field, "thread_modeled");
            }
        }
    }
}
