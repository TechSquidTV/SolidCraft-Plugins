//! Manifest text whose dialog fields keep the order the plugin gives them.
//!
//! `serde_json` sorts an object's keys. The host reads a form marked
//! `"x-solidcraft-field-order": "declared"` in the order its fields are written, so
//! those fields are written in the plugin's own order. Everything else stays sorted.

use serde::ser::{Serialize, SerializeMap, Serializer};
use serde_json::{Map, Value};

const DECLARED: &str = "x-solidcraft-field-order";

/// The declared order of the fields of the entry with this name.
type Orders<'a> = &'a dyn Fn(&str) -> &'a [&'a str];

struct Ordered<'a> {
    value: &'a Value,
    orders: Orders<'a>,
    /// The order of the entry this value is in.
    order: &'a [&'a str],
    /// This object is the `properties` of a form with a declared order.
    fields: bool,
}

impl Serialize for Ordered<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let order = match (self.value.get("input_schema"), self.value["name"].as_str()) {
            (Some(_), Some(entry)) => (self.orders)(entry),
            _ => self.order,
        };
        let child = |value, fields| Ordered {
            value,
            orders: self.orders,
            order,
            fields,
        };
        match self.value {
            Value::Object(map) => {
                let mut entries: Vec<_> = map.iter().collect();
                if self.fields {
                    entries.sort_by_key(|(key, _)| position(self.order, key));
                }
                let form = map.get(DECLARED).is_some_and(|order| order == "declared");
                let mut out = serializer.serialize_map(Some(entries.len()))?;
                for (key, value) in entries {
                    out.serialize_entry(key, &child(value, form && key == "properties"))?;
                }
                out.end()
            }
            Value::Array(items) => {
                serializer.collect_seq(items.iter().map(|value| child(value, false)))
            }
            other => other.serialize(serializer),
        }
    }
}

fn position(order: &[&str], key: &str) -> usize {
    order
        .iter()
        .position(|name| *name == key)
        .unwrap_or(order.len())
}

/// `manifest` as `plugin.json` stores it. A form with a declared order has to have
/// exactly the fields `orders` gives for its entry.
pub fn pretty<'a>(manifest: &'a Value, orders: Orders<'a>) -> Result<String, String> {
    for entry in manifest["runtime"]["entries"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let schema = &entry["input_schema"];
        if schema[DECLARED] == "declared" {
            let name = entry["name"].as_str().unwrap_or_default();
            check(schema["properties"].as_object(), orders(name))?;
        }
    }
    let text = serde_json::to_string_pretty(&Ordered {
        value: manifest,
        orders,
        order: &[],
        fields: false,
    });
    Ok(text.map_err(|e| e.to_string())? + "\n")
}

fn check(fields: Option<&Map<String, Value>>, order: &[&str]) -> Result<(), String> {
    let fields = fields.ok_or("a form with a declared field order has no fields")?;
    let missing = order.iter().find(|key| !fields.contains_key(**key));
    let extra = fields.keys().find(|key| !order.contains(&key.as_str()));
    match (missing, extra) {
        (Some(key), _) => Err(format!("the field order names {key}, which the form lacks")),
        (_, Some(key)) => Err(format!("the field order does not place {key}")),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn manifest(order: &str) -> Value {
        json!({"runtime": {"entries": [{"name": "make", "input_schema": {
            "properties": {"a": {"z": 1, "b": 2}, "m": {}, "z": {}},
            DECLARED: order,
        }}, {"name": "other", "input_schema": {
            "properties": {"b": {}, "y": {}}, DECLARED: order,
        }}]}})
    }

    /// `make` in the order given, beside another entry with an order of its own.
    fn text(manifest: &Value, make: &[&str]) -> Result<String, String> {
        pretty(manifest, &|entry| match entry {
            "make" => make,
            _ => &["y", "b"],
        })
    }

    #[test]
    fn only_a_declared_form_leaves_the_sorted_order() {
        let written = manifest("declared");
        let text = text(&written, &["z", "a", "m"]).unwrap();
        let at = |key: &str| text.find(&format!("\n            \"{key}\": {{")).unwrap();
        assert!(at("z") < at("a") && at("a") < at("m"), "{text}");
        assert!(at("y") < at("b"), "{text}");
        // A field's own keys stay sorted, and the content is the same.
        assert!(text.find("\"b\": 2").unwrap() < text.find("\"z\": 1").unwrap());
        assert_eq!(
            serde_json::from_str::<Value>(&text).unwrap(),
            manifest("declared")
        );
        let sorted = manifest("schema");
        assert_eq!(
            pretty(&sorted, &|_| &["z", "a", "m"]).unwrap(),
            serde_json::to_string_pretty(&sorted).unwrap() + "\n"
        );
    }

    #[test]
    fn a_declared_form_places_every_field() {
        let form = manifest("declared");
        assert!(text(&form, &["z", "a"]).unwrap_err().contains("place m"));
        let more = text(&form, &["z", "a", "m", "q"]).unwrap_err();
        assert!(more.contains("names q"), "{more}");
    }
}
