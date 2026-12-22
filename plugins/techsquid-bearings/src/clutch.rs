//! A one-way clutch from its bore, keyways and closure, or from typed sizes.
use bearings::csk::{self, Closure, Geometry, Keyway};
use plugin_kit::{input, FieldError};
use serde_json::Value;

/// The Bore choice that shows boxes for the sizes. A clutch there starts as `CUSTOM_START`.
pub const CUSTOM: &str = "Custom";
pub const CUSTOM_START: csk::Csk = csk::Csk::Csk12Pp;

pub const NONE: &str = "None";
pub const INNER: &str = "Inner";
/// Only for typed sizes: no listed clutch has just this one.
pub const OUTER: &str = "Outer";
pub const BOTH: &str = "Inner and outer";
pub const KEYWAYS: [&str; 4] = [NONE, INNER, OUTER, BOTH];

/// The words ball bearings use too, except for the one clutch size with a single seal.
pub fn closure_label(closure: Closure) -> &'static str {
    match closure {
        Closure::DustCovers => "Shielded",
        Closure::LipSeals => "Sealed",
        Closure::SingleLipSeal => "Sealed one side",
    }
}

pub fn keyways_label(geometry: &Geometry) -> &'static str {
    match (&geometry.inner_keyway, &geometry.outer_keyway) {
        (None, None) => NONE,
        (Some(_), None) => INNER,
        (None, Some(_)) => OUTER,
        (Some(_), Some(_)) => BOTH,
    }
}

pub(crate) fn parse(v: &Value) -> Result<Geometry, FieldError> {
    let keyways = input::choice(v, "keyways", NONE)?;
    if !KEYWAYS.contains(&keyways) {
        return Err(FieldError::new("keyways", "choose a listed option"));
    }
    let closure = input::choice(v, "closure", closure_label(Closure::DustCovers))?;
    let closure = Closure::ALL
        .into_iter()
        .find(|c| closure_label(*c) == closure)
        .ok_or_else(|| FieldError::new("closure", "clutches come Shielded or Sealed"))?;
    let mut geometry = if input::choice(v, "bore", crate::DEFAULT_BORE)? == CUSTOM {
        custom(v, keyways, closure)?
    } else {
        listed(v, keyways, closure)?
    };
    for (name, keyway) in [
        ("inner", &mut geometry.inner_keyway),
        ("outer", &mut geometry.outer_keyway),
    ] {
        if let Some(keyway) = keyway {
            let field = |size: &str| format!("{name}_keyway_{size}");
            keyway.width = input::length_or(v, &field("width"), keyway.width)?;
            keyway.depth = input::length_or(v, &field("depth"), keyway.depth)?;
            keyway.angle_degrees = angle(v, &field("angle"), keyway.angle_degrees)?;
        }
    }
    geometry.validate().map_err(|e| {
        let field = match e.part {
            csk::Part::Bore => "custom_bore",
            csk::Part::Diameter => "custom_diameter",
            csk::Part::Width => "custom_width",
            csk::Part::InnerKeyway(csk::Slot::Width) => "inner_keyway_width",
            csk::Part::InnerKeyway(csk::Slot::Depth) => "inner_keyway_depth",
            csk::Part::InnerKeyway(csk::Slot::Angle) => "inner_keyway_angle",
            csk::Part::OuterKeyway(csk::Slot::Width) => "outer_keyway_width",
            csk::Part::OuterKeyway(csk::Slot::Depth) => "outer_keyway_depth",
            csk::Part::OuterKeyway(csk::Slot::Angle) => "outer_keyway_angle",
        };
        FieldError::new(field, e.reason)
    })?;
    Ok(geometry)
}

/// The one listed clutch with these choices.
fn listed(v: &Value, keyways: &str, closure: Closure) -> Result<Geometry, FieldError> {
    let clutches = csk::ALL.map(csk::Csk::geometry);
    let bore = crate::by_bore(v, "one-way clutches", &clutches, |g| g.dimensions())?;
    let sized = crate::by_diameter(v, &bore, |g| g.dimensions())?;
    let keyed: Vec<_> = sized
        .into_iter()
        .filter(|g| keyways_label(g) == keyways)
        .collect();
    if keyed.is_empty() {
        return Err(FieldError::new(
            "keyways",
            "an outer keyway alone needs Bore set to Custom",
        ));
    }
    keyed
        .into_iter()
        .find(|g| g.closure == closure)
        .ok_or_else(|| {
            FieldError::new(
                "closure",
                format!("this clutch doesn't come {}", closure_label(closure)),
            )
        })
}

fn custom(v: &Value, keyways: &str, closure: Closure) -> Result<Geometry, FieldError> {
    let start = CUSTOM_START.geometry();
    let length = |field: &str, default: f64| {
        let value = input::length_or(v, field, default)?;
        input::check_length(field, value).map(|()| value)
    };
    Ok(Geometry {
        designation: None,
        closure,
        bore: length("custom_bore", start.bore)?,
        diameter: length("custom_diameter", start.diameter)?,
        width: length("custom_width", start.width)?,
        inner_keyway: start
            .inner_keyway
            .filter(|_| [INNER, BOTH].contains(&keyways)),
        outer_keyway: start
            .outer_keyway
            .filter(|_| [OUTER, BOTH].contains(&keyways)),
    })
}

fn angle(v: &Value, field: &str, default: f64) -> Result<f64, FieldError> {
    let degrees = match v.get(field) {
        None | Some(Value::Null) => default,
        Some(value) => value
            .as_f64()
            .filter(|a| a.is_finite())
            .ok_or_else(|| FieldError::new(field, "must be a finite number of degrees"))?,
    };
    let wrapped = degrees.rem_euclid(360.0);
    // A tiny negative angle rounds up to exactly 360, and -0 prints as a different name.
    Ok(if wrapped == 0.0 || wrapped >= 360.0 {
        0.0
    } else {
        wrapped
    })
}

/// A keyway's sizes in the form, by the field's last word.
pub fn keyway_size(keyway: Keyway, size: &str) -> f64 {
    match size {
        "width" => keyway.width,
        "depth" => keyway.depth,
        _ => keyway.angle_degrees,
    }
}
