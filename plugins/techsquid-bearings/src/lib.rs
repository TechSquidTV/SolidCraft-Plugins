//! One form for every bearing: its type, bore, outside diameter, keyways and closure name
//! exactly one listed part. A clutch can also take typed sizes. The row under the form, the
//! `result` field, says which part that is.
pub mod clutch;
pub mod provider;

use bearings::{csk, Bearing, Closure, Envelope};
use plugin_kit::{
    component::{self, Library},
    input, place, FieldError, Runner,
};
use serde_json::{json, Value};

pub const PLUGIN: &str = "techsquid-bearings";
const MANIFEST: &str = include_str!("../plugin.json");
const ENTRY: &str = "make-bearing";

pub const BALL: &str = "Ball bearing";
pub const CLUTCH: &str = "One-way clutch";
pub const DEFAULT_BORE: &str = "8";

#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Bearing(Bearing),
    Clutch(csk::Geometry),
}

pub struct Params {
    pub part: Part,
    place: place::PlaceInput,
}

pub fn parse(v: &Value) -> Result<Params, FieldError> {
    input::workflow_fields(v, MANIFEST, ENTRY)?;
    let part = part(v)?;
    let checked = match &part {
        Part::Bearing(b) => {
            parts::catalog::validate_selection(v, provider::REVISION, &b.representation())
        }
        Part::Clutch(g) => {
            parts::catalog::validate_selection(v, provider::REVISION, &csk::representation(g))
        }
    };
    checked.map_err(|e| FieldError::new(e.field, e.reason))?;
    Ok(Params {
        part,
        place: place::parse_input(v)?,
    })
}

fn part(v: &Value) -> Result<Part, FieldError> {
    match input::choice(v, "type", BALL)? {
        BALL => ball(v).map(Part::Bearing),
        CLUTCH => clutch::parse(v).map(Part::Clutch),
        _ => Err(FieldError::new(
            "type",
            format!("choose {BALL} or {CLUTCH}"),
        )),
    }
}

fn ball(v: &Value) -> Result<Bearing, FieldError> {
    let bore = by_bore(v, "ball bearings", &bearings::ALL, |b| b.dimensions())?;
    let sized = by_diameter(v, &bore, |b| b.dimensions())?;
    let closure = input::choice(v, "closure", Closure::MetalShields.label())?;
    sized
        .into_iter()
        .find(|b| b.closure().label() == closure)
        .ok_or_else(|| {
            FieldError::new(
                "closure",
                "choose Shielded or Sealed. Only the 6 mm bore comes Open",
            )
        })
}

/// The parts of `all` with the chosen bore.
fn by_bore<T: Clone>(
    v: &Value,
    name: &str,
    all: &[T],
    size: impl Fn(&T) -> Envelope,
) -> Result<Vec<T>, FieldError> {
    let chosen = input::choice(v, "bore", DEFAULT_BORE)?;
    let found: Vec<T> = all
        .iter()
        .filter(|part| size(part).bore.to_string() == chosen)
        .cloned()
        .collect();
    if found.is_empty() {
        let bores = listed(all.iter().map(|part| size(part).bore));
        return Err(FieldError::new(
            "bore",
            format!("{name} come with a bore of {bores} mm"),
        ));
    }
    Ok(found)
}

/// The parts of one bore with the chosen outside diameter, or with the smallest.
fn by_diameter<T: Clone>(
    v: &Value,
    bore: &[T],
    size: impl Fn(&T) -> Envelope,
) -> Result<Vec<T>, FieldError> {
    let diameter = |part: &T| size(part).diameter;
    let smallest = bore.iter().map(diameter).fold(f64::INFINITY, f64::min);
    let smallest = smallest.to_string();
    let chosen = input::choice(v, "diameter", &smallest)?;
    let found: Vec<T> = bore
        .iter()
        .filter(|part| diameter(part).to_string() == chosen)
        .cloned()
        .collect();
    if found.is_empty() {
        let diameters = listed(bore.iter().map(diameter));
        return Err(FieldError::new(
            "diameter",
            format!("this bore comes with an outside diameter of {diameters} mm"),
        ));
    }
    Ok(found)
}

fn listed(sizes: impl Iterator<Item = f64>) -> String {
    let mut sizes: Vec<f64> = sizes.collect();
    sizes.sort_by(f64::total_cmp);
    sizes.dedup();
    let sizes: Vec<_> = sizes.iter().map(f64::to_string).collect();
    sizes.join(", ")
}

/// The part's name and size, for the run's report.
pub fn summary(part: &Part) -> String {
    let (name, size) = match part {
        Part::Bearing(b) => (b.designation().to_string(), b.dimensions()),
        Part::Clutch(g) => (
            match g.designation {
                Some(listed) if g.customized() => format!("{} custom", listed.designation()),
                Some(listed) => listed.designation().to_string(),
                None => "Custom clutch".to_string(),
            },
            g.dimensions(),
        ),
    };
    format!("{name}, {size} mm")
}

/// What the form shows as its result while the choices make no part.
const NO_PART: &str = "Not possible";

/// The form's last rows, the part's name and width. Their boxes show about 14 characters, so a
/// changed clutch isn't named after the one it started from.
pub fn result_rows(part: &Part) -> [String; 2] {
    let (name, size) = match part {
        Part::Bearing(b) => (b.designation(), b.dimensions()),
        Part::Clutch(g) => (
            g.designation
                .filter(|_| !g.customized())
                .map_or("Custom clutch", |listed| listed.designation()),
            g.dimensions(),
        ),
    };
    [name.to_string(), format!("{} mm", size.width)]
}

/// The dialog hook: fills in the result rows. SolidCraft drops a stale reply itself.
pub fn result(values: &Value) -> Value {
    let [name, width] = part(values).map_or_else(
        |_| [NO_PART.to_string(), String::new()],
        |p| result_rows(&p),
    );
    json!({"result": {"value": name}, "result_width": {"value": width}})
}

pub fn make(r: &mut impl Runner, p: &Params) -> Result<Value, String> {
    match &p.part {
        Part::Bearing(b) => place_part(r, &p.place, json!({"part": b}), |library| {
            b.ensure(library, PLUGIN)
        }),
        Part::Clutch(g) => place_part(r, &p.place, json!({"specification": g}), |library| {
            csk::ensure(g, library, PLUGIN)
        }),
    }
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

plugin_kit::guest! {
    manifest: MANIFEST,
    entries: [{
        entry: "make-bearing", noun: "bearing",
        parse: parse, make: make,
        describe: |p: &crate::Params| crate::summary(&p.part),
    }],
}

plugin_kit::dialog_hook! { "make-bearing" => crate::result }

#[cfg(test)]
mod tests;
