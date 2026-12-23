//! The lines a dialog draws under its fields, for [`dialog_hook!`](crate::dialog_hook):
//! the sizes the choices give, or what to change when they can't be built. SolidCraft
//! draws them from 0.52, on a field that is shown and not in a folded section.

use crate::host::{labelled, manifest_labels};
use crate::{place, FieldError};
use serde_json::{json, Value};

/// A field's key and the line under it.
pub type Hint = (String, String);

/// The hook's reply that draws these hints.
pub fn patches(hints: Vec<Hint>) -> Value {
    let patch = |(field, hint)| (field, json!({ "hint": hint }));
    Value::Object(hints.into_iter().map(patch).collect())
}

/// The dialog's values with nothing picked. Picks change no size, and half-made ones
/// would hide the rest.
pub fn unpicked(values: &Value) -> Value {
    let mut values = values.clone();
    if let Some(fields) = values.as_object_mut() {
        fields.remove(place::FIELD);
    }
    values
}

/// The hint of a part that can't be built. It goes on the error's own field, or on `shown`
/// when that field is folded away, and then names the field from there.
pub fn refusal(err: FieldError, shown: Option<&str>, manifest: &str) -> Hint {
    match shown {
        None => (err.field, sentence(&err.reason)),
        Some(shown) => {
            let hint = labelled(&manifest_labels(manifest), &err.field, &err.reason);
            (shown.to_string(), hint)
        }
    }
}

/// The hints that have something to say.
pub fn said<const N: usize>(hints: [(&str, Option<String>); N]) -> Vec<Hint> {
    hints
        .into_iter()
        .filter_map(|(field, hint)| Some((field.to_string(), hint?)))
        .collect()
}

/// An error's reason follows its field's name; a hint stands alone.
fn sentence(reason: &str) -> String {
    let mut letters = reason.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"{"runtime": {"entries": [{"name": "make", "input_schema":
        {"properties": {"width": {"title": "Custom width"}}}}]}}"#;

    #[test]
    fn a_reply_patches_only_the_fields_with_a_hint() {
        let hints = said([("size", Some("5 mm wide".into())), ("create", None)]);
        assert_eq!(patches(hints), json!({"size": {"hint": "5 mm wide"}}));
        let picked = json!({"size": "M3", "placement": [{"type": "body"}]});
        assert_eq!(unpicked(&picked), json!({"size": "M3"}));
    }

    #[test]
    fn a_folded_field_is_named_from_the_one_above_it() {
        let err = || FieldError::new("width", "must be wider than the thread");
        let on = |shown| refusal(err(), shown, MANIFEST);
        let (field, hint) = on(None);
        assert_eq!(
            (field.as_str(), hint.as_str()),
            ("width", "Must be wider than the thread")
        );
        let (field, hint) = on(Some("size"));
        assert_eq!(
            (field.as_str(), hint.as_str()),
            ("size", "Custom width: must be wider than the thread")
        );
    }
}
