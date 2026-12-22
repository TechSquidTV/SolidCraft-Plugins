//! Generate catalog choices, the Bearings dialog schemas and reference tables.

mod bearings_manifest;
mod ordered;

use std::{env, fs, path::Path, process::ExitCode};

use serde_json::{json, Value};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<_> = env::args().skip(1).collect();
    let write = match args.as_slice() {
        [option] if option == "--write" => true,
        [option] if option == "--check" => false,
        _ => return Err("usage: cargo run -p catalog-tool -- --check|--write".into()),
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let strings = |items: &[&str]| items.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let rail_sizes = extrusions::profile::SIZES
        .iter()
        .map(|s| s.0.to_string())
        .collect();
    for (plugin, fields) in [
        (
            "techsquid-v-wheels",
            vec![(
                "make-v-wheel",
                "size",
                wheels::ALL
                    .into_iter()
                    .map(|w| w.name().to_string())
                    .collect(),
            )],
        ),
        (
            "techsquid-nuts",
            vec![
                ("make-nut", "size", techsquid_nuts::provider::labels()),
                ("make-nut", "style", strings(&techsquid_nuts::nut::STYLES)),
            ],
        ),
        (
            "techsquid-screws",
            vec![
                (
                    "make-screw",
                    "size",
                    strings(&techsquid_screws::provider::COMMON_SIZES),
                ),
                (
                    "make-screw",
                    "head",
                    techsquid_screws::screw::Head::ALL
                        .into_iter()
                        .map(|h| h.label().to_string())
                        .collect(),
                ),
            ],
        ),
        (
            "techsquid-extrusions",
            vec![
                ("make-extrusion", "size", rail_sizes),
                ("make-t-nut", "size", strings(&extrusions::tnut::THREADS)),
            ],
        ),
    ] {
        update(
            &root.join(format!("plugins/{plugin}/plugin.json")),
            fields,
            write,
        )?;
    }
    update_manifest(
        &root.join("plugins/techsquid-inserts/plugin.json"),
        write,
        |manifest| {
            let fields = &mut manifest["runtime"]["entries"][0]["input_schema"]["properties"];
            fields["size"]["oneOf"] = json!(insert_sizes());
            insert_choices(fields);
            Ok(())
        },
    )?;
    update_manifest(
        &root.join("plugins/techsquid-bearings/plugin.json"),
        write,
        |manifest| {
            manifest["runtime"]["entries"] = json!(bearings_manifest::entries());
            Ok(())
        },
    )?;
    let mut bearings_table = String::from(
        "| Designation | Supplier | Part number | Bore × OD × width (mm) | Closure / mounting | Exterior |\n|---|---|---|---|---|---|\n",
    );
    for bearing in bearings::ALL {
        let d = bearing.dimensions();
        let closure = match bearing.closure() {
            bearings::Closure::Open => "Open, visible balls",
            bearings::Closure::RubberSeals => "Rubber seals, both sides",
            bearings::Closure::MetalShields => "Metal shields, both sides",
        };
        bearings_table.push_str(&format!(
            "| {} | {} | {} | {} × {} × {} | {closure} | {} |\n",
            bearing.designation(),
            bearing.supplier().map_or("Unassigned", |s| s.name),
            bearing.sku().unwrap_or("—"),
            d.bore,
            d.diameter,
            d.width,
            bearing.basis().label()
        ));
    }
    for csk in bearings::csk::ALL {
        let d = csk.dimensions();
        let basis = csk_exterior_basis(csk).label();
        bearings_table.push_str(&format!(
            "| {} | Unassigned | — | {} × {} × {} | {} ([reference]({})) | {basis} |\n",
            csk.designation(),
            d.bore,
            d.diameter,
            d.width,
            csk.mounting_description(),
            csk.source().url
        ));
    }
    let mut wheels_table = String::from("| Part | OpenBuilds SKU | OD × bare width (mm) | Bearings | Internal shim, OD × bore × width (mm) |\n|---|---|---|---|---|\n");
    for wheel in wheels::ALL {
        let (diameter, width) = wheel.dimensions();
        let shim = wheel.shim();
        wheels_table.push_str(&format!(
            "| {} | {} | {diameter} × {width} | 2 × {} | {} × {} × {} |\n",
            wheel.name(),
            wheel.sku().unwrap_or("Unconfirmed"),
            wheel.bearing().designation(),
            shim.diameter(),
            shim.bore(),
            shim.thickness()
        ));
    }
    update_table(
        &root.join("plugins/techsquid-bearings/README.md"),
        &bearings_table,
        write,
    )?;
    let mut lock_nuts = String::from("| Size | Across flats (mm) | Overall height (mm) | Hex height (mm) |\n|---|---:|---:|---:|\n");
    for nut in fasteners::lock_nut::sizes() {
        lock_nuts.push_str(&format!(
            "| M{} | {} | {} | {} |\n",
            nut.nominal, nut.across_flats, nut.height, nut.hex_height
        ));
    }
    for (plugin, table) in [
        ("techsquid-nuts", lock_nuts),
        ("techsquid-bearings", bearings_table),
        ("techsquid-v-wheels", wheels_table),
    ] {
        update_table(
            &root.join(format!("plugins/{plugin}/REFERENCE.md")),
            &table,
            write,
        )?;
    }
    Ok(())
}

/// Every insert size, each offered only with its own supplier. A run that names no
/// supplier is CNC Kitchen's, so those sizes ask for "not JLC3DP".
fn insert_sizes() -> Vec<Value> {
    use techsquid_inserts::{catalog, insert, jlc};
    let jlc3dp = json!({"field": "supplier", "eq": insert::JLC3DP});
    let cnc_kitchen = json!({"not": jlc3dp});
    catalog::labels()
        .map(|size| json!({"const": size, "x-solidcraft-when": cnc_kitchen}))
        .chain(jlc::ALL.iter().map(|insert| {
            json!({"const": insert.part, "title": insert.label, "x-solidcraft-when": jlc3dp})
        }))
        .collect()
}

/// CNC Kitchen lists a glue-in hole for some sizes, and SolidCraft has a tap for all but
/// one. Each rule names the sizes that miss out, because the default size has both.
fn insert_choices(fields: &mut Value) {
    use techsquid_inserts::{catalog, insert};
    let sizes = |keep: &dyn Fn(&str) -> bool| catalog::labels().filter(|s| keep(s)).collect();
    let no_step: Vec<&str> = sizes(&|size| catalog::stepped(size).is_none());
    let no_tap: Vec<&str> =
        sizes(&|size| insert::parse(&json!({"size": size, "thread_modeled": true})).is_err());
    fields["hole_type"]["oneOf"] = json!([
        {"const": insert::STRAIGHT},
        {"const": insert::STEPPED,
            "x-solidcraft-when": {"not": {"field": "size", "in": no_step}}},
    ]);
    fields["thread_modeled"]["x-solidcraft-defaults"] =
        json!([{"when": {"field": "size", "in": no_tap}, "value": false}]);
}

/// A dropdown's sizes, the ones `limited` says offered only while `when` holds.
fn sizes_when(choices: Vec<String>, limited: impl Fn(&str) -> bool, when: Value) -> Value {
    choices
        .into_iter()
        .map(|size| {
            if limited(&size) {
                json!({"const": size, "x-solidcraft-when": when})
            } else {
                json!({"const": size})
            }
        })
        .collect()
}

/// Ends a list of sizes with the choice that shows the box to type one in.
fn add_custom(size: &mut Value) {
    let custom = json!({"const": fasteners::designation::CUSTOM, "title": "Custom…"});
    size["oneOf"].as_array_mut().unwrap().push(custom);
}

/// The order of a dialog's fields, for a form that shows them as declared.
fn field_order(plugin: &Value, entry: &str) -> &'static [&'static str] {
    match plugin.as_str() {
        Some("techsquid-extrusions") if entry == "make-t-nut" => {
            &techsquid_extrusions::tnut::FIELD_ORDER
        }
        Some("techsquid-bearings") => &bearings_manifest::FIELD_ORDER,
        Some("techsquid-extrusions") => &techsquid_extrusions::rail::FIELD_ORDER,
        Some("techsquid-nuts") => &techsquid_nuts::nut::FIELD_ORDER,
        Some("techsquid-v-wheels") => &techsquid_v_wheels::FIELD_ORDER,
        Some("techsquid-inserts") => &techsquid_inserts::insert::FIELD_ORDER,
        Some("techsquid-screws") => &techsquid_screws::screw::FIELD_ORDER,
        _ => &[],
    }
}

fn csk_exterior_basis(csk: bearings::csk::Csk) -> bearings::exterior::Basis {
    bearings::csk::exterior::resolve(&csk.geometry())
        .expect("valid CSK preset")
        .provenance
        .basis
}

fn update_table(path: &Path, table: &str, write: bool) -> Result<(), String> {
    const START: &str = "<!-- catalog-table:start -->";
    const END: &str = "<!-- catalog-table:end -->";
    let original = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let (before, rest) = original
        .split_once(START)
        .ok_or("catalog table has no start marker")?;
    let (_, after) = rest
        .split_once(END)
        .ok_or("catalog table has no end marker")?;
    let updated = format!("{before}{START}\n\n{table}\n{END}{after}");
    if updated != original {
        if !write {
            return Err(
                "catalog reference table is stale; run cargo run -p catalog-tool -- --write".into(),
            );
        }
        fs::write(path, updated).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn update(path: &Path, fields: Vec<(&str, &str, Vec<String>)>, write: bool) -> Result<(), String> {
    update_manifest(path, write, |manifest| {
        let entries = manifest["runtime"]["entries"]
            .as_array_mut()
            .ok_or("plugin manifest has no entry list")?;
        for (entry, field, choices) in fields {
            let workflow = entries
                .iter_mut()
                .find(|e| e["name"] == entry)
                .ok_or("manifest has no insertion workflow")?;
            let property = workflow["input_schema"]["properties"]
                .get_mut(field)
                .ok_or_else(|| format!("{entry} has no {field} field"))?;
            if entry == "make-extrusion" && field == "size" {
                let two_rows = |size: &str| {
                    extrusions::profile::Grid::of(size).is_some_and(|grid| grid.nx > 1)
                };
                property["oneOf"] = sizes_when(
                    choices,
                    two_rows,
                    json!({"not": {"field": "slot", "eq": "V-slot"}}),
                );
            } else if entry == "make-nut" && field == "size" {
                let lock_sizes: std::collections::BTreeSet<_> = fasteners::lock_nut::sizes()
                    .map(|row| format!("M{}", fasteners::metric::number(row.nominal)))
                    .collect();
                property["oneOf"] = sizes_when(
                    choices,
                    |size| !lock_sizes.contains(size),
                    json!({"not": {"field": "style", "eq": techsquid_nuts::nut::NYLON_INSERT}}),
                );
                add_custom(property);
            } else if entry == "make-screw" && field == "size" {
                property["oneOf"] = sizes_when(choices, |_| false, Value::Null);
                add_custom(property);
            } else {
                property["enum"] = json!(choices);
            }
        }
        Ok(())
    })
}

fn update_manifest(
    path: &Path,
    write: bool,
    edit: impl FnOnce(&mut Value) -> Result<(), String>,
) -> Result<(), String> {
    let original = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let current: Value = serde_json::from_str(&original).map_err(|e| e.to_string())?;
    let mut manifest = current;
    edit(&mut manifest)?;
    let mut commands: std::collections::BTreeSet<String> =
        serde_json::from_value(manifest["runtime"]["commands"].clone())
            .map_err(|e| e.to_string())?;
    commands.extend(plugin_kit::component::commands().map(str::to_string));
    manifest["runtime"]["commands"] = json!(commands);
    // The text, not the value: the order of the fields is part of the dialog.
    let updated = ordered::pretty(&manifest, &|entry| field_order(&manifest["id"], entry))?;
    if updated != original {
        if !write {
            return Err(
                "catalog fields are stale; run cargo run -p catalog-tool -- --write".into(),
            );
        }
        fs::write(path, updated).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generation_keeps_packages_insertion_only() {
        let plugins = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins");
        for plugin in fs::read_dir(plugins).unwrap() {
            let manifest = plugin.unwrap().path().join("plugin.json");
            if !manifest.is_file() {
                continue;
            }
            let text = fs::read_to_string(&manifest).unwrap();
            let value: Value = serde_json::from_str(&text).unwrap();
            assert!(
                serde_json::to_vec(&value).unwrap().len() <= 128 * 1024,
                "{} exceeds the host's 128 KiB limit after packaging as compact JSON",
                manifest.display()
            );
            let entries = value["runtime"]["entries"].as_array().unwrap();
            assert!(!entries.is_empty());
            for entry in entries {
                assert_eq!(entry["effect"], "edit", "{}", manifest.display());
                assert_ne!(entry["name"], "catalog", "{}", manifest.display());
            }
            // Re-running the generator must not restore a discovery entry.
            update(&manifest, vec![], false).unwrap();
        }
    }
}
