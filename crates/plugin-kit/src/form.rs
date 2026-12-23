//! What a dialog shows for the values in it, read from `plugin.json` as SolidCraft reads
//! it. The plugins' unit tests use it to hold a form's conditions to what `parse` takes.
//!
//! SolidCraft drops a hidden field from a run without a word, a program's run included,
//! and refuses a choice that is not offered. So a field is hidden only where the plugin
//! has no use for it, and a choice is withheld only where it could not build.

use crate::hint::Hint;
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::fmt::Debug;

const VISIBLE: &str = "x-solidcraft-visible-when";
const OFFERED: &str = "x-solidcraft-when";
const DEFAULTS: &str = "x-solidcraft-defaults";
const SECTION: &str = "x-solidcraft-section";
const SECTION_OPEN: &str = "x-solidcraft-section-open";

pub struct Form {
    schema: Value,
}

/// The fields [`Form::check`] saw hidden, and the choices it saw withheld as
/// `field: choice`.
#[derive(Debug, Default)]
pub struct Seen {
    pub hidden: BTreeSet<String>,
    pub withheld: BTreeSet<String>,
}

impl Form {
    /// The form of `entry`. Panics when the manifest has none.
    pub fn of(manifest: &str, entry: &str) -> Form {
        let manifest: Value = serde_json::from_str(manifest).expect("a manifest is JSON");
        let entries = manifest["runtime"]["entries"].as_array();
        let entry = entries
            .into_iter()
            .flatten()
            .find(|e| e["name"] == entry)
            .unwrap_or_else(|| panic!("no entry {entry}"));
        Form {
            schema: entry["input_schema"].clone(),
        }
    }

    pub fn schema(&self) -> &Value {
        &self.schema
    }

    fn fields(&self) -> &Map<String, Value> {
        self.schema["properties"].as_object().expect("form fields")
    }

    /// Every value a dropdown lists, whether or not a condition withholds it.
    pub fn choices(&self, key: &str) -> Vec<Value> {
        let field = &self.fields()[key];
        match (field["enum"].as_array(), field["oneOf"].as_array()) {
            (Some(listed), _) => listed.clone(),
            (_, Some(options)) => options.iter().map(|o| o["const"].clone()).collect(),
            _ => panic!("{key} is not a dropdown"),
        }
    }

    pub fn shows(&self, key: &str, run: &Value) -> bool {
        let condition = self.fields()[key].get(VISIBLE);
        condition.is_none_or(|c| self.holds(c, run))
    }

    /// Whether the dropdown `key` offers `choice` beside the other values of `run`.
    pub fn offers(&self, key: &str, choice: &Value, run: &Value) -> bool {
        let options = self.fields()[key]["oneOf"].as_array();
        let option = options
            .into_iter()
            .flatten()
            .find(|o| o["const"] == *choice);
        let condition = option.and_then(|o| o.get(OFFERED));
        condition.is_none_or(|c| self.holds(c, run))
    }

    /// Whether the dialog can hold these values: every field shown, every choice offered.
    pub fn allows(&self, run: &Value) -> bool {
        let mut values = run.as_object().expect("a run").iter();
        values.all(|(key, value)| self.shows(key, run) && self.offers(key, value, run))
    }

    /// What SolidCraft takes a field to be in `run`: a field left out is its default. The
    /// plugin guide says one left out matches nothing, which 0.68 doesn't do.
    fn value(&self, key: &str, run: &Value) -> Option<Value> {
        if let Some(value) = run.get(key) {
            return Some(value.clone());
        }
        let field = &self.fields()[key];
        let rules = field[DEFAULTS].as_array().into_iter().flatten();
        let mut met = rules.filter(|rule| self.holds(&rule["when"], run));
        met.next()
            .map(|rule| &rule["value"])
            .or(field.get("default"))
            .cloned()
    }

    /// A hidden field matches no value.
    fn holds(&self, condition: &Value, run: &Value) -> bool {
        let list = |key: &str| condition[key].as_array();
        if let Some(inner) = condition.get("not") {
            return !self.holds(inner, run);
        }
        if let Some(any) = list("any") {
            return any.iter().any(|c| self.holds(c, run));
        }
        if let Some(all) = list("all") {
            return all.iter().all(|c| self.holds(c, run));
        }
        let field = condition["field"].as_str().expect("a condition's field");
        let shown = self.shows(field, run);
        let Some(value) = self.value(field, run).filter(|_| shown) else {
            return false;
        };
        condition.get("eq") == Some(&value) || list("in").is_some_and(|l| l.contains(&value))
    }

    /// `base` with every choice of `keys`, each also left out as a program may.
    pub fn runs(&self, base: Value, keys: &[&str]) -> Vec<Value> {
        keys.iter().fold(vec![base], |runs, key| {
            let choices = self.choices(key);
            runs.into_iter()
                .flat_map(|run| {
                    let chosen = choices.iter().map(|choice| {
                        let mut run = run.clone();
                        run[*key] = choice.clone();
                        run
                    });
                    std::iter::once(run.clone())
                        .chain(chosen)
                        .collect::<Vec<_>>()
                })
                .collect()
        })
    }

    /// What the dialog sends for `chosen` when every other field is left alone: the
    /// defaults of the fields it shows.
    pub fn opened(&self, chosen: &Value) -> Value {
        let keys = self.fields().keys().filter(|key| self.shows(key, chosen));
        keys.filter_map(|key| Some((key.clone(), self.value(key, chosen)?)))
            .collect::<Map<_, _>>()
            .into()
    }

    /// Panics when one of `hints` for a run is one SolidCraft wouldn't draw: on a hidden
    /// field, or in a section of `order`, the form's own, that starts folded. SolidCraft
    /// ignores a whole reply that names a field the form doesn't have, or that has a hint
    /// over 1024 bytes.
    pub fn check_hints(&self, order: &[&str], runs: &[Value], hints: impl Fn(&Value) -> Vec<Hint>) {
        let mut folded = BTreeSet::new();
        let mut fold = false;
        for key in order {
            let field = &self.fields()[*key];
            if field.get(SECTION).is_some() {
                fold = field[SECTION_OPEN] == false;
            }
            if fold {
                folded.insert(*key);
            }
        }
        for run in runs {
            let run = self.opened(run);
            for (field, hint) in hints(&run) {
                assert!(self.shows(&field, &run), "{field} is hidden: {run}");
                assert!(!folded.contains(field.as_str()), "{field} is folded: {run}");
                assert!(!hint.is_empty() && hint.len() <= 1024, "{hint}");
            }
        }
    }

    /// Panics when a field hidden from one of `runs` would change what the run makes, or a
    /// choice withheld from it would build. `made` is the run's result, with nothing in it
    /// that the run doesn't use. `values` has two unlike values of a field, or its only one.
    pub fn check<T: PartialEq + Debug, E>(
        &self,
        runs: &[Value],
        values: impl Fn(&str) -> Vec<Value>,
        made: impl Fn(&Value) -> Result<T, E>,
    ) -> Seen {
        let mut seen = Seen::default();
        for run in runs {
            for (key, value) in run.as_object().expect("a run") {
                if self.shows(key, run) && !self.offers(key, value, run) {
                    assert!(
                        made(run).is_err(),
                        "{key} withholds a choice that builds: {run}"
                    );
                    seen.withheld.insert(format!("{key}: {value}"));
                }
            }
            for key in self.fields().keys().filter(|key| !self.shows(key, run)) {
                seen.hidden.insert(key.clone());
                let mut without = run.clone();
                without.as_object_mut().expect("a run").remove(key);
                let Ok(plain) = made(&without) else { continue };
                for value in values(key) {
                    let mut with = without.clone();
                    with[key] = value;
                    // Refused, or the same as without it.
                    if let Ok(other) = made(&with) {
                        assert_eq!(other, plain, "{key} is hidden and matters: {with}");
                    }
                }
            }
        }
        seen
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn form() -> Form {
        let manifest = json!({"runtime": {"entries": [{"name": "make", "input_schema": {
        "properties": {
            "kind": {"default": "plain", "enum": ["plain", "cut"]},
            "size": {"default": "S", "oneOf": [{"const": "S"},
                {"const": "L", OFFERED: {"not": {"field": "kind", "eq": "cut"}}}]},
            "depth": {"default": 1, VISIBLE: {"field": "kind", "eq": "cut"},
                DEFAULTS: [{"when": {"field": "size", "in": ["S"]}, "value": 2}]},
            "deep": {VISIBLE: {"any": [{"field": "depth", "eq": 9},
                {"all": [{"field": "kind", "eq": "cut"}, {"field": "size", "eq": "L"}]}]}},
        }}}]}});
        Form::of(&manifest.to_string(), "make")
    }

    #[test]
    fn a_hidden_or_missing_field_matches_nothing() {
        let form = form();
        assert!(form.shows("deep", &json!({"kind": "cut", "depth": 9})));
        assert!(form.shows("deep", &json!({"kind": "cut", "size": "L"})));
        // `depth` is hidden for a plain part, so its value counts for nothing.
        assert!(!form.shows("deep", &json!({"kind": "plain", "depth": 9})));
        assert!(!form.shows("depth", &json!({})));
        assert!(form.offers("size", &json!("L"), &json!({})));
        assert!(!form.offers("size", &json!("L"), &json!({"kind": "cut"})));
        assert!(form.allows(&json!({"kind": "cut", "size": "S", "depth": 3})));
        assert!(!form.allows(&json!({"kind": "cut", "size": "L"})));
        assert!(!form.allows(&json!({"depth": 3})));
    }

    #[test]
    fn the_dialog_sends_the_defaults_of_the_fields_it_shows() {
        let form = form();
        assert_eq!(
            form.opened(&json!({})),
            json!({"kind": "plain", "size": "S"})
        );
        let cut = json!({"kind": "cut", "size": "S", "depth": 2});
        assert_eq!(form.opened(&json!({"kind": "cut"})), cut);
        assert_eq!(form.opened(&json!({"kind": "cut", "depth": 1}))["depth"], 1);
        assert_eq!(form.runs(json!({}), &["kind", "size"]).len(), 9);
    }

    #[test]
    fn a_hint_is_only_on_a_field_the_form_draws() {
        let manifest = json!({"runtime": {"entries": [{"name": "make", "input_schema": {
        "properties": {
            "kind": {"default": "plain"},
            "depth": {"default": 1, VISIBLE: {"field": "kind", "eq": "cut"}},
            "width": {SECTION: "Custom", SECTION_OPEN: false},
            "height": {},
            "tip": {SECTION: "Tip"},
        }}}]}});
        let form = Form::of(&manifest.to_string(), "make");
        let order = ["kind", "depth", "width", "height", "tip"];
        let drawn = |field: &str, run: Value| {
            let hints = |_: &Value| vec![(field.to_string(), "3 mm".to_string())];
            let check = || form.check_hints(&order, &[run], hints);
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(check)).is_ok()
        };
        assert!(drawn("kind", json!({})));
        assert!(!drawn("depth", json!({})));
        assert!(drawn("depth", json!({"kind": "cut"})));
        assert!(!drawn("width", json!({})));
        assert!(!drawn("height", json!({})));
        assert!(drawn("tip", json!({})));
    }

    #[test]
    fn a_check_reports_what_it_saw_and_stops_at_a_field_that_matters() {
        let form = form();
        let runs = form.runs(json!({}), &["kind", "size"]);
        let made = |run: &Value| match (&run["kind"], &run["size"]) {
            (kind, size) if kind == "cut" && size == "L" => Err(()),
            _ => Ok(()),
        };
        let seen = form.check(&runs, |_| vec![json!(3)], made);
        assert_eq!(Vec::from_iter(seen.hidden), ["deep", "depth"]);
        assert_eq!(Vec::from_iter(seen.withheld), ["size: \"L\""]);
        let caught = |made: fn(&Value) -> Result<Value, ()>| {
            std::panic::catch_unwind(|| form.check(&runs, |_| vec![json!(3)], made)).is_err()
        };
        assert!(caught(|run| Ok(run["depth"].clone())));
        assert!(caught(|_| Ok(Value::Null)));
    }
}
