pub mod csk;
pub mod provider;

use bearings::{Bearing, Closure, Envelope, EnvelopeFilter, EnvelopeMatch, Size};
use plugin_kit::{
    component::{self, Library},
    input, place, FieldError, Runner,
};
use serde_json::{json, Value};

pub const PLUGIN: &str = "techsquid-bearings";
const MANIFEST: &str = include_str!("../plugin.json");

pub struct Params {
    pub bearing: Bearing,
    place: place::PlaceInput,
}

pub fn parse(v: &Value) -> Result<Params, FieldError> {
    input::workflow_fields(v, MANIFEST, "make-bearing")?;
    let closure = closure(v)?;
    match input::choice(v, "find_by", "Size")? {
        "Size" => {}
        "Dimensions" => return by_dimensions(v, closure),
        _ => return Err(FieldError::new("find_by", "choose Size or Dimensions")),
    }
    unused(v, &MATCH, "set Find by to Dimensions to use this")?;
    let size = input::choice(v, "size", "608")?;
    let size = Size::ALL
        .iter()
        .find(|s| s.label() == size)
        .ok_or_else(|| FieldError::new("size", "choose a listed bearing size"))?;
    let bearing = bearings::ALL
        .into_iter()
        .find(|b| b.size() == *size && b.closure() == closure)
        .ok_or_else(|| FieldError::new("closure", "Open is available only for size 626"))?;
    finish(v, bearing)
}

/// The dimensions a search takes.
const MATCH: [&str; 3] = ["match_bore", "match_diameter", "match_width"];

/// Refuses `fields` where they'd be ignored. Only a program sends them there.
fn unused(v: &Value, fields: &[&str], reason: &str) -> Result<(), FieldError> {
    match fields.iter().find(|field| !v[**field].is_null()) {
        Some(field) => Err(FieldError::new(*field, reason)),
        None => Ok(()),
    }
}

fn closure(v: &Value) -> Result<Closure, FieldError> {
    let choice = input::choice(v, "closure", "Shielded")?;
    Closure::ALL
        .into_iter()
        .find(|c| c.label() == choice)
        .ok_or_else(|| FieldError::new("closure", "choose Shielded, Sealed or Open"))
}

fn finish(v: &Value, bearing: Bearing) -> Result<Params, FieldError> {
    parts::catalog::validate_selection(v, provider::REVISION, &bearing.representation())
        .map_err(|e| FieldError::new(e.field, e.reason))?;
    Ok(Params {
        bearing,
        place: place::parse_input(v)?,
    })
}

fn by_dimensions(v: &Value, closure: Closure) -> Result<Params, FieldError> {
    let candidates = bearings::ALL.into_iter().filter(|b| b.closure() == closure);
    let (field, selection) =
        match_dimensions(v, candidates, |b| (b.size().label(), b.dimensions()))?;
    let bearing = match selection {
        EnvelopeMatch::One(bearing) => bearing,
        EnvelopeMatch::None if closure == Closure::Open => {
            return Err(FieldError::new(
                "closure",
                "Open is available only for size 626 (6 × 19 × 6 mm)",
            ));
        }
        EnvelopeMatch::None => {
            return Err(FieldError::new(
                field,
                "no bearing matches these nominal dimensions and closure",
            ));
        }
        EnvelopeMatch::Ambiguous(reason) => return Err(FieldError::new(field, reason)),
    };
    finish(v, bearing)
}

fn optional_length(v: &Value, field: &str) -> Result<Option<f64>, FieldError> {
    let value = input::optional_length(v, field)?;
    if let Some(length) = value {
        input::check_length(field, length)?;
    }
    Ok(value)
}

fn match_dimensions<T: Copy>(
    v: &Value,
    candidates: impl Iterator<Item = T>,
    describe: impl Fn(T) -> (&'static str, Envelope),
) -> Result<(&'static str, EnvelopeMatch<T>), FieldError> {
    let filter = EnvelopeFilter {
        bore: optional_length(v, MATCH[0])?,
        diameter: optional_length(v, MATCH[1])?,
        width: optional_length(v, MATCH[2])?,
    };
    let Some(field) = MATCH.into_iter().find(|field| !v[*field].is_null()) else {
        return Err(FieldError::new(
            MATCH[0],
            "enter at least one nominal dimension in mm",
        ));
    };
    Ok((field, filter.select(candidates, describe)))
}

pub fn make(r: &mut impl Runner, p: &Params) -> Result<Value, String> {
    place_part(r, &p.place, json!({"part":p.bearing}), |library| {
        p.bearing.ensure(library, PLUGIN)
    })
}

fn place_part<R: Runner>(
    r: &mut R,
    placement: &place::PlaceInput,
    mut result: Value,
    ensure: impl FnOnce(&mut Library<'_, R>) -> Result<component::Handle, String>,
) -> Result<Value, String> {
    let places = place::resolve_each(r, placement)?;
    let (placed, report) = component::insert(r, 64, &places, "Bearings", ensure, |_, _| Ok(()))?;
    result["library"] = report;
    Ok(component::with_placements(result, &places, Some(&placed)))
}

#[cfg(target_arch = "wasm32")]
fn describe(p: &Params) -> String {
    format!("Bearing {}", p.bearing.designation())
}

plugin_kit::guest! {
    manifest: MANIFEST,
    entries: [{
        entry: "make-bearing", noun: "bearing",
        parse: parse, make: make,
        describe: describe,
    }, {
        entry: "make-csk", noun: "CSK clutch",
        parse: csk::parse, make: csk::make,
        describe: csk::describe,
    }],
}

#[cfg(test)]
mod tests {
    use super::*;
    fn error(params: serde_json::Value) -> FieldError {
        parse(&params).err().expect("invalid bearing selection")
    }

    #[test]
    fn defaults_and_retired_inputs() {
        for input in [json!({}), json!({"size":"","closure":""})] {
            assert_eq!(parse(&input).unwrap().bearing, Bearing::MisumiB608zz);
        }
        for old in [
            "625 2RS",
            "105ZZ",
            "B626",
            "B6203ZZ",
            "5 x 10 x 4.2",
            "By dimensions",
        ] {
            assert_eq!(error(json!({"size":old})).field, "size");
        }
        assert_eq!(error(json!({"size":"625","closure":"ZZ"})).field, "closure");
        assert_eq!(
            error(json!({"size":"608","match_width":4})).field,
            "match_width"
        );
        assert_eq!(error(json!({"find_by":"Bore"})).field, "find_by");
        assert_eq!(
            error(json!({"narrow_by_closure":"Sealed"})).field,
            "narrow_by_closure"
        );
        assert_eq!(
            error(json!({"size":"608","closure":"Open"})).field,
            "closure"
        );
    }

    #[test]
    fn all_selections_resolve_by_size_and_by_dimensions() {
        for b in bearings::ALL {
            let d = b.dimensions();
            let named =
                parse(&json!({"size":b.size().label(),"closure":b.closure().label()})).unwrap();
            let matched = search(json!({"closure":b.closure().label(),
                "match_bore":d.bore,"match_diameter":d.diameter,"match_width":d.width}))
            .unwrap();
            assert_eq!(named.bearing, b);
            assert_eq!(matched.bearing, named.bearing);
        }
    }

    fn search(mut params: Value) -> Result<Params, FieldError> {
        params["find_by"] = json!("Dimensions");
        parse(&params)
    }

    fn search_error(params: Value) -> FieldError {
        search(params).err().expect("invalid dimension search")
    }

    #[test]
    fn partial_dimensions_filter_the_selected_closure_and_explain_ambiguity() {
        assert_eq!(
            search(json!({"match_width":7})).unwrap().bearing,
            Bearing::MisumiB608zz
        );
        assert_eq!(
            search(json!({"match_bore":6,"closure":"Open"}))
                .unwrap()
                .bearing,
            Bearing::MisumiB626
        );
        let ambiguous = search_error(json!({"match_bore":17}));
        assert_eq!(ambiguous.field, "match_bore");
        for hint in [
            "6003 (17 × 35 × 10 mm)",
            "6203 (17 × 40 × 12 mm)",
            "outside diameter",
        ] {
            assert!(ambiguous.reason.contains(hint));
        }
        assert_eq!(
            search_error(json!({"match_bore":17,"closure":"Open"})).field,
            "closure"
        );
        assert!(search_error(json!({"match_bore":17,"match_width":14}))
            .reason
            .contains("no bearing"));
        for value in [json!(-1), json!(0), json!("17"), json!(1001)] {
            assert_eq!(
                search_error(json!({"match_width":value})).field,
                "match_width"
            );
        }
        assert_eq!(search_error(json!({"closure":"Open"})).field, "match_bore");
    }

    #[test]
    fn manifest_identifies_the_plugin() {
        let m: Value = serde_json::from_str(include_str!("../plugin.json")).unwrap();
        assert_eq!(m["id"], PLUGIN);
    }

    #[test]
    fn the_dialog_offers_open_only_for_the_626() {
        let form = plugin_kit::form::Form::of(MANIFEST, "make-bearing");
        assert!(form.schema().get("required").is_none());
        let runs = form.runs(json!({}), &["find_by", "size", "closure"]);
        let seen = form.check(&runs, values, |v| parse(v).map(|p| p.bearing));
        assert_eq!(Vec::from_iter(seen.withheld), ["closure: \"Open\""]);
        let by_size = |run: &&Value| run["find_by"] != "Dimensions" && form.allows(run);
        for run in runs.iter().filter(by_size) {
            assert!(parse(&form.opened(run)).is_ok(), "{run}");
        }
    }

    fn values(key: &str) -> Vec<Value> {
        match key {
            "size" => vec![json!("625"), json!("6000")],
            _ => vec![json!(7), json!(8)],
        }
    }

    #[test]
    fn the_dialog_shows_the_fields_of_one_way_to_find_a_bearing() {
        let form = plugin_kit::form::Form::of(MANIFEST, "make-bearing");
        let runs = form.runs(json!({"match_width": 7}), &["find_by", "size"]);
        let seen = form.check(&runs, values, |v| parse(v).map(|p| p.bearing));
        assert_eq!(
            Vec::from_iter(seen.hidden),
            ["match_bore", "match_diameter", "match_width", "size"]
        );
        let (size, search) = (form.opened(&json!({})), json!({"find_by": "Dimensions"}));
        assert!(form.shows("size", &size) && !form.shows("match_bore", &size));
        assert!(!form.shows("size", &search) && form.shows("match_bore", &search));
        let err = error(json!({"match_width": 7}));
        assert_eq!(err.field, "match_width");
        assert!(err.reason.contains("Find by"));
    }
}
