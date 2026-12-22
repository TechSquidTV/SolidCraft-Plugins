//! The size a fastener dialog sends.
//!
//! A designation is the size string `solid.thread` already accepts (`M3`, `M8x1`,
//! `1/2-10 ACME`). The plugin does not parse the thread form itself.

use plugin_kit::{input, FieldError};
use serde_json::Value;

/// The Size choice that reads the size typed in `typed_size`.
pub const CUSTOM: &str = "Custom";

/// The field the size is read from: `typed_size` when Size is Custom, `size` otherwise.
/// An error in the size belongs on that field.
pub fn size_field(v: &Value) -> &'static str {
    match v["size"].as_str().map(str::trim) {
        Some(CUSTOM) => "typed_size",
        _ => "size",
    }
}

/// Read the size: a listed one, or the typed one when Size is Custom, so the dialog can
/// offer the common sizes in a list and still take any other.
pub fn designation(v: &Value, default: &str) -> Result<String, FieldError> {
    let field = size_field(v);
    let typed = input::optional_text(v, "typed_size", "must be a size such as \"M8x1\"")?;
    let text = match (field, typed) {
        ("typed_size", Some(typed)) => typed,
        ("typed_size", None) => {
            return Err(FieldError::new(field, "type a size such as M8x1"));
        }
        // The dialog hides the box, and SolidCraft drops it from a run.
        (_, Some(_)) => {
            return Err(FieldError::new(
                "typed_size",
                "set Size to Custom to use this",
            ));
        }
        (_, None) => match v.get("size") {
            None => default,
            Some(Value::String(s)) => s.trim(),
            Some(_) => {
                return Err(FieldError::new("size", "must be a string such as \"M6\""));
            }
        },
    };
    check_designation(text).map_err(|e| e.moved("size", field))?;
    Ok(text.to_string())
}

pub fn check_designation(s: &str) -> Result<(), FieldError> {
    if s.is_empty()
        || s.chars().count() > 64
        || s.chars()
            .any(|c| c.is_control() || (c.is_whitespace() && c != ' '))
    {
        return Err(FieldError::new(
            "size",
            "must be 1 to 64 characters, written the way SolidCraft writes the size",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn designation_defaults_and_trims() {
        assert_eq!(designation(&json!({}), "M6").unwrap(), "M6");
        assert_eq!(
            designation(&json!({"size": " M8x1 "}), "M6").unwrap(),
            "M8x1"
        );
    }

    #[test]
    fn custom_reads_the_typed_size() {
        let v = json!({"size": "Custom", "typed_size": " M8x1 "});
        assert_eq!(designation(&v, "M6").unwrap(), "M8x1");
        assert_eq!(size_field(&v), "typed_size");
        for blank in [json!(null), json!(""), json!("  ")] {
            let listed = json!({"size": "M4", "typed_size": blank});
            assert_eq!(designation(&listed, "M6").unwrap(), "M4");
            assert_eq!(size_field(&listed), "size");
            let err = designation(&json!({"size": "Custom", "typed_size": blank}), "M6");
            assert_eq!(err.unwrap_err().field, "typed_size");
        }
    }

    #[test]
    fn a_typed_size_is_refused_on_its_own_field() {
        for (typed, reason) in [(json!("M3\tx"), "64 characters"), (json!(8), "M8x1")] {
            let v = json!({"size": "Custom", "typed_size": typed});
            let err = designation(&v, "M6").unwrap_err();
            assert_eq!(err.field, "typed_size");
            assert!(err.reason.contains(reason), "{}", err.reason);
        }
        // Beside a listed size, or with none named, it would be ignored.
        for v in [
            json!({"size": "M4", "typed_size": "M8x1"}),
            json!({"typed_size": "M8x1"}),
        ] {
            let err = designation(&v, "M6").unwrap_err();
            assert_eq!(err.field, "typed_size");
            assert!(err.reason.contains("Size to Custom"));
        }
    }

    #[test]
    fn designation_rejects_a_blank_or_a_number() {
        assert_eq!(
            designation(&json!({"size": "  "}), "M6").unwrap_err().field,
            "size"
        );
        assert_eq!(
            designation(&json!({"size": 6}), "M6").unwrap_err().field,
            "size"
        );
    }
}
