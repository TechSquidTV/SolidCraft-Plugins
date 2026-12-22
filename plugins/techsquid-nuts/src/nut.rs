//! Plain hex and nylon-insert lock nut parameters. Sizes are millimetres.
//!
//! The bearing face sits on a sketch point. The sketch normal points outward and the nut
//! stands on that side. Blank dimensions use the selected style’s table. A fine
//! pitch such as `M8x1` keeps the M8 nut and passes that pitch to the bore.

use fasteners::clearance::Hole;
use fasteners::designation;
use fasteners::lock_nut::LockNut;
use fasteners::metric;
use fasteners::nut::{self, NutSize};
pub use plugin_kit::create::Create;
use plugin_kit::create::Words;
use plugin_kit::input::{self, FieldError};
use plugin_kit::place::{self, PlaceInput};
use serde_json::Value;

pub const PLAIN_HEX: &str = "Plain hex";
pub const NYLON_INSERT: &str = "Nylon-insert lock nut";
pub const STYLES: [&str; 2] = [PLAIN_HEX, NYLON_INSERT];

pub const DEFAULT_DESIGNATION: &str = "M3";

/// The dialog's order: the style decides the sizes, so it comes first. `catalog-tool`
/// writes the manifest's fields in it.
pub const FIELD_ORDER: [&str; 9] = [
    "style",
    "size",
    "typed_size",
    "create",
    "pocket_adjust",
    "placement",
    "thread_modeled",
    "custom_width",
    "custom_thickness",
];

/// What a run makes. A pocket needs a part under the point, so the default is the nut
/// alone, which also stands on the origin with nothing selected.
pub const CREATE: Words = Words {
    part_only: "Nut only",
    both: "Nut and pocket",
    cut_only: "Pocket only",
    default: Create::Part,
    part: "nut",
    cut: "pocket",
    cuts: "pockets",
    make: "cut",
    made: "cut",
};

/// Gap between each flat of the nut and its pocket, when the field is left alone. A
/// printed pocket comes out small, and a nut has to drop in.
pub const DEFAULT_POCKET_ADJUST: f64 = 0.2;
/// The widest gap the dialog takes.
pub const MAX_POCKET_ADJUST: f64 = 1.0;

/// A hexagonal pocket the nut sits in, flush with the surface, over a clearance hole
/// for its bolt.
#[derive(Clone, Debug, PartialEq)]
pub struct Pocket {
    pub across_flats: f64,
    pub depth: f64,
    /// The ISO 273 medium clearance hole for the bolt.
    pub clearance: Hole,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Params {
    /// Explicit dimension overrides and non-ISO pitches are custom configurations.
    pub product: crate::provider::NutProduct,
    pub lock: Option<LockNut>,
    pub create: Create,
    /// The pocket to cut in the part. Empty when only the nut is made.
    pub pocket: Option<Pocket>,
    /// The nut designation, using the catalog diameter when the input matches a row.
    pub designation: String,
    pub across_flats: f64,
    pub height: f64,
    pub major: f64,
    pub pitch: f64,
    /// `da` max. Empty when the size is not in the table.
    pub countersink: Option<f64>,
    /// `c` max. Empty when the size is not in the table, and the chamfer then runs to the flats.
    pub chamfer_max: Option<f64>,
    /// `solid.hole`'s `modeled`. The dialog calls this `thread_modeled`.
    pub modeled: bool,
    pub place: PlaceInput,
}

impl Params {
    pub fn hex_height(&self) -> f64 {
        self.lock.map_or(self.height, |lock| lock.hex_height)
    }
}

pub fn parse(v: &Value) -> Result<Params, FieldError> {
    input::workflow_fields(v, include_str!("../plugin.json"), "make-nut")?;
    let designation = designation::designation(v, DEFAULT_DESIGNATION)?;
    let size_field = designation::size_field(v);
    let across_flats = input::optional_length(v, "custom_width")?;
    let height = input::optional_length(v, "custom_thickness")?;
    let modeled = input::flag(v, "thread_modeled", true)?;
    let place = place::parse_input(v)?;
    let size = metric::parse_metric(&designation)
        .map_err(|e| e.moved("size", size_field))?
        .ok_or_else(|| FieldError::new(size_field, "use a metric size such as M6 or M8x1"))?;
    let lock = match input::choice(v, "style", PLAIN_HEX)? {
        PLAIN_HEX => None,
        NYLON_INSERT => {
            let lock = LockNut::for_major(size.major).ok_or_else(|| {
                FieldError::new(
                    size_field,
                    "choose a supported DIN 985 size, such as M5 or M8",
                )
            })?;
            Some(lock.with_envelope(across_flats, height))
        }
        _ => {
            return Err(FieldError::new(
                "style",
                "choose Plain hex or Nylon-insert lock nut",
            ))
        }
    };
    let overrides = across_flats.is_some() || height.is_some();
    let (outer, major, standard_pitch) = match lock {
        Some(lock) => (
            (lock.across_flats, lock.height, None, None),
            lock.nominal,
            metric::coarse_pitch(lock.nominal),
        ),
        None => {
            let listed = nut::standard_nut(size.major);
            (
                resolve_body(listed, across_flats, height)?,
                listed.map_or(size.major, |row| row.nominal),
                listed.map(|row| row.pitch),
            )
        }
    };
    let (across_flats, height, countersink, chamfer_max) = outer;
    // The lookup tolerates numerical noise. Use its diameter for both the host
    // thread and purchasing identity, preserving the pitch the user requested.
    if size.pitch >= major {
        return Err(FieldError::new(
            size_field,
            format!("pitch must be shorter than the M{major} catalog diameter"),
        ));
    }
    let designation = if major == size.major {
        designation
    } else if standard_pitch == Some(size.pitch) {
        format!("M{major}")
    } else {
        format!("M{major}x{}", size.pitch)
    };
    let create = CREATE.parse(v)?;
    let pocket = if create.cut() {
        let adjust = match input::optional_length_or_zero(v, "pocket_adjust")? {
            None => DEFAULT_POCKET_ADJUST,
            Some(adjust) if (0.0..=MAX_POCKET_ADJUST).contains(&adjust) => adjust,
            Some(_) => {
                return Err(FieldError::new(
                    "pocket_adjust",
                    format!("must be between 0 and {MAX_POCKET_ADJUST} mm"),
                ))
            }
        };
        let clearance = Hole::for_major(major).ok_or_else(|| {
            FieldError::new(
                size_field,
                format!(
                    "ISO 273 has no clearance hole for M{}, so the pocket has no bolt hole; pick a listed size or use Nut only",
                    metric::number(major)
                ),
            )
        })?;
        Some(Pocket {
            across_flats: across_flats + 2.0 * adjust,
            depth: height,
            clearance,
        })
    } else {
        None
    };
    let p = Params {
        product: crate::provider::NutProduct::resolve(
            lock,
            overrides || standard_pitch != Some(size.pitch),
        ),
        lock,
        create,
        pocket,
        designation,
        across_flats,
        height,
        major,
        pitch: size.pitch,
        countersink,
        chamfer_max,
        modeled,
        place,
    };
    validate(&p)?;
    parts::catalog::validate_selection(
        v,
        crate::provider::REVISION,
        &crate::provider::representation(&p),
    )
    .map_err(|e| FieldError::new(e.field, e.reason))?;
    Ok(p)
}

fn validate(p: &Params) -> Result<(), FieldError> {
    designation::check_designation(&p.designation).map_err(|e| e.moved("size", "typed_size"))?;
    input::check_length("custom_width", p.across_flats)?;
    input::check_length("custom_thickness", p.height)?;
    if p.across_flats <= p.major {
        return Err(FieldError::new(
            "custom_width",
            "must be wider than the thread",
        ));
    }
    let end = nut::end_chamfer(p.across_flats, p.chamfer_max);
    if p.hex_height() <= 2.0 * end.axial {
        return Err(FieldError::new(
            "custom_thickness",
            "must be taller than the two end chamfers",
        ));
    }
    // A listed countersink is still cut when the body is overridden. It has to stay
    // inside the flats, and the two ends must not meet.
    if let Some(da) = p.countersink {
        if p.across_flats <= da {
            return Err(FieldError::new(
                "custom_width",
                "must be wider than the countersink",
            ));
        }
        let depth = nut::countersink_depth(p.major, da);
        if p.height <= 2.0 * depth {
            return Err(FieldError::new(
                "custom_thickness",
                "must be taller than the two countersinks",
            ));
        }
    }
    Ok(())
}

fn resolve_body(
    listed: Option<NutSize>,
    across_flats: Option<f64>,
    height: Option<f64>,
) -> Result<(f64, f64, Option<f64>, Option<f64>), FieldError> {
    let (across_flats, height) = match (across_flats, height, listed) {
        (Some(across_flats), Some(height), _) => (across_flats, height),
        (None, None, Some(nut)) => (nut.across_flats, nut.height),
        (Some(across_flats), None, Some(nut)) => (across_flats, nut.height),
        (None, Some(height), Some(nut)) => (nut.across_flats, height),
        (Some(_), None, None) => {
            return Err(FieldError::new("custom_thickness", BOTH));
        }
        (None, Some(_), None) => {
            return Err(FieldError::new("custom_width", BOTH));
        }
        (None, None, None) => {
            return Err(FieldError::new("custom_width", NO_STANDARD));
        }
    };
    let countersink = listed.map(|nut| nut.countersink);
    let chamfer_max = listed.map(|nut| nut.chamfer_max);
    Ok((across_flats, height, countersink, chamfer_max))
}

const BOTH: &str = "set the width across the flats and the height, or leave both empty";
const NO_STANDARD: &str =
    "this size has no ISO 4032 nut here; set the width across the flats and the height";

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_blank_form_is_an_m3_nut_like_the_screw_form() {
        let blank = parse(&json!({})).unwrap();
        let m3 = parse(&json!({"size": "M3"})).unwrap();
        assert_eq!(blank.designation, "M3");
        assert_eq!(blank, m3);
    }

    #[test]
    fn an_m6_is_the_iso_4032_m6() {
        let p = parse(&json!({"size": "M6"})).unwrap();
        assert_eq!(p.designation, "M6");
        assert_eq!(p.across_flats, 10.0);
        assert_eq!(p.height, 5.2);
        assert_eq!(p.major, 6.0);
        assert_eq!(p.pitch, 1.0);
        assert_eq!(p.countersink, Some(6.75));
        assert_eq!(p.chamfer_max, Some(0.5));
        assert!(p.modeled);
        assert!(!parse(&json!({"thread_modeled": false})).unwrap().modeled);
    }

    #[test]
    fn a_fine_pitch_keeps_the_m8_nut() {
        let p = parse(&json!({"size": "M8x1"})).unwrap();
        assert_eq!(p.designation, "M8x1");
        assert_eq!(p.across_flats, 13.0);
        assert_eq!(p.height, 6.8);
        assert_eq!(p.pitch, 1.0);
    }

    #[test]
    fn matched_diameters_drive_the_thread_and_pocket_without_rounding_a_custom_pitch() {
        for style in STYLES {
            for (input, thread) in [
                ("M5.0000001", "M5"),
                ("M4.9999999x0.8", "M5"),
                ("M5.0000001x0.51234", "M5x0.51234"),
            ] {
                let p = parse(
                    &json!({"style": style, "size": "Custom", "typed_size": input, "create": "Nut and pocket"}),
                )
                .unwrap();
                assert_eq!((p.major, p.designation.as_str()), (5.0, thread));
                assert_eq!(p.pocket.unwrap().clearance, Hole::Size("M5".into()));
            }
        }
        let pitch_at_nominal = json!({"size": "Custom", "typed_size": "M5.0000001x5"});
        assert_eq!(parse(&pitch_at_nominal).unwrap_err().field, "typed_size");
        let v = json!({"style": NYLON_INSERT, "size": "Custom", "typed_size": "M5.00001x0.8"});
        assert_eq!(parse(&v).unwrap_err().field, "typed_size");
        let p = parse(
            &json!({"size": "Custom", "typed_size": "M5.00001x0.8", "custom_width": 9, "custom_thickness": 6}),
        )
        .unwrap();
        assert_eq!((p.major, p.designation.as_str()), (5.00001, "M5.00001x0.8"));
    }

    #[test]
    fn a_bare_m3_5_takes_the_table_pitch() {
        let p = parse(&json!({"size": "M3.5"})).unwrap();
        assert_eq!(p.designation, "M3.5");
        assert_eq!(p.across_flats, 6.0);
        assert_eq!(p.height, 2.8);
        assert_eq!(p.pitch, 0.6);
    }

    #[test]
    fn one_override_keeps_the_other_standard() {
        let wider = parse(&json!({"size": "M6", "custom_width": 11.0})).unwrap();
        assert_eq!(wider.across_flats, 11.0);
        assert_eq!(wider.height, 5.2);
        let taller = parse(&json!({"size": "M6", "custom_thickness": 6.0})).unwrap();
        assert_eq!(taller.across_flats, 10.0);
        assert_eq!(taller.height, 6.0);
    }

    #[test]
    fn an_unlisted_size_needs_both_dimensions() {
        let err = parse(&json!({"size": "M7x1"})).unwrap_err();
        assert_eq!(err.field, "custom_width");
        let p = parse(&json!({
            "size": "M7x1",
            "custom_width": 11.0,
            "custom_thickness": 5.5,
        }))
        .unwrap();
        assert_eq!(p.designation, "M7x1");
        assert_eq!(p.major, 7.0);
        assert!(p.countersink.is_none());
        assert!(p.chamfer_max.is_none());
    }

    #[test]
    fn a_nut_narrower_than_the_thread_is_refused() {
        let err = parse(&json!({"size": "M6", "custom_width": 6.0})).unwrap_err();
        assert_eq!(err.field, "custom_width");
    }

    #[test]
    fn a_nut_shorter_than_its_chamfers_is_refused() {
        let err = parse(&json!({"size": "M6", "custom_thickness": 0.5})).unwrap_err();
        assert_eq!(err.field, "custom_thickness");
    }

    #[test]
    fn a_countersink_must_fit_the_overridden_body() {
        let narrow = parse(&json!({"size": "M64", "custom_width": 65.0})).unwrap_err();
        assert_eq!(narrow.field, "custom_width");
        let short = parse(&json!({"size": "M64", "custom_thickness": 2.5})).unwrap_err();
        assert_eq!(short.field, "custom_thickness");
    }

    #[test]
    fn every_standard_size_parses() {
        for nut in fasteners::nut::sizes() {
            let designation = format!("M{}", metric::number(nut.nominal));
            let p = parse(&json!({"size": designation})).unwrap();
            assert_eq!(p.across_flats, nut.across_flats, "{designation}");
            assert_eq!(p.height, nut.height, "{designation}");
        }
    }

    #[test]
    fn custom_takes_any_typed_size() {
        let p = parse(&json!({"size": "Custom", "typed_size": "M8x1"})).unwrap();
        assert_eq!(p.designation, "M8x1");
        assert_eq!(p.across_flats, 13.0);
    }

    #[test]
    fn the_dialog_offers_and_hides_what_the_nut_allows() {
        let form = plugin_kit::form::Form::of(include_str!("../plugin.json"), "make-nut");
        assert_eq!(form.schema()["x-solidcraft-field-order"], "declared");
        // With conditions in the form the host holds a program to `required` too.
        assert!(form.schema().get("required").is_none());
        let runs = form.runs(json!({}), &["style", "size", "create"]);
        let values = |key: &str| match key {
            "pocket_adjust" => vec![json!(0.0), json!(0.5)],
            "thread_modeled" => vec![json!(false)],
            "typed_size" => vec![json!("M8x1"), json!("M7")],
            other => panic!("{other} is hidden but has no values here"),
        };
        // A pocket alone has no thread, so only its size counts.
        let made = |v: &Value| {
            parse(v).map(|p| match p.create.part() {
                true => format!("{p:?}"),
                false => format!("{:?}", p.pocket),
            })
        };
        let seen = form.check(&runs, values, made);
        assert_eq!(
            Vec::from_iter(seen.hidden),
            ["pocket_adjust", "thread_modeled", "typed_size"]
        );
        // The sizes DIN 985 doesn't list.
        assert_eq!(seen.withheld.len(), 13, "{:?}", seen.withheld);
        assert!(form.shows("typed_size", &json!({"size": "Custom"})));
        let listed = |size: &Value| size != "Custom";
        for size in form.choices("size").into_iter().filter(listed) {
            let p = parse(&json!({"size": size})).unwrap();
            assert!(p.countersink.is_some(), "{size} is not in the table");
        }
        // Custom needs a size typed before it builds.
        let ready = |run: &&Value| run["size"] != "Custom" && form.allows(run);
        for run in runs.iter().filter(ready) {
            parse(&form.opened(run)).unwrap_or_else(|e| panic!("{run}: {e:?}"));
        }
    }

    #[test]
    fn an_inch_size_is_not_a_metric_nut() {
        let err = parse(&json!({"size": "1/4-20 UNC"})).unwrap_err();
        assert_eq!(err.field, "size");
    }

    #[test]
    fn a_pocket_is_the_nut_plus_a_gap_on_each_flat() {
        let p = parse(&json!({})).unwrap();
        assert_eq!(p.create, Create::Part);
        assert_eq!(p.pocket, None);
        let p = parse(&json!({"size": "M6", "create": "Nut and pocket"})).unwrap();
        let pocket = p.pocket.unwrap();
        // ISO 4032 M6: 10 across the flats and 5.2 high.
        assert!((pocket.across_flats - 10.4).abs() < 1e-9);
        assert_eq!(pocket.depth, 5.2);
        assert_eq!(pocket.clearance, Hole::Size("M6".into()));
        let tight =
            parse(&json!({"size": "M6", "create": "Pocket only", "pocket_adjust": 0})).unwrap();
        assert_eq!(tight.pocket.unwrap().across_flats, 10.0);
        let fine = parse(&json!({"size": "Custom", "typed_size": "M8x1", "create": "Pocket only"}))
            .unwrap();
        assert_eq!(fine.pocket.unwrap().clearance, Hole::Size("M8".into()));
        // M3.5 is in ISO 273 but not in the host's clearance table: a plain diameter.
        let odd =
            parse(&json!({"size": "Custom", "typed_size": "M3.5", "create": "Nut and pocket"}))
                .unwrap();
        assert_eq!(odd.pocket.unwrap().clearance, Hole::Diameter(3.9));
        // M7.5x1 has no ISO 273 hole, so the pocket is refused before anything is cut.
        let err = parse(&json!({
            "size": "Custom", "typed_size": "M7.5x1", "create": "Pocket only",
            "custom_width": 12, "custom_thickness": 6,
        }))
        .unwrap_err();
        assert_eq!(err.field, "typed_size");
        let err = parse(&json!({"create": "Pocket only", "pocket_adjust": 2})).unwrap_err();
        assert_eq!(err.field, "pocket_adjust");
        let err = parse(&json!({"create": "Tray"})).unwrap_err();
        assert_eq!(err.field, "create");
    }

    #[test]
    fn a_bad_typed_size_is_reported_on_typed_size() {
        let err = parse(&json!({"size": "Custom", "typed_size": "M7.5"})).unwrap_err();
        assert_eq!(err.field, "typed_size");
        let err = parse(&json!({"size": "Custom", "typed_size": "1/4-20 UNC"})).unwrap_err();
        assert_eq!(err.field, "typed_size");
        let err = parse(&json!({"size": "1/4-20 UNC"})).unwrap_err();
        assert_eq!(err.field, "size");
    }

    #[test]
    fn a_listed_size_is_a_plain_decimal() {
        // M3.5 is an ISO 4032 size, and ISO 261 gives it a coarse pitch.
        assert_eq!(
            parse(&json!({"size": "Custom", "typed_size": "M3.5"}))
                .unwrap()
                .pitch,
            0.6
        );
        assert!(parse(&json!({"size": "Custom", "typed_size": "M1e1"})).is_err());
        assert!(parse(&json!({"size": "Custom", "typed_size": "M+3.5"})).is_err());
        assert!(parse(&json!({"size": "Custom", "typed_size": "M3."})).is_err());
    }
}
