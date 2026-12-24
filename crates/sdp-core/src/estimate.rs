//! The Feature Lock list: every feature with its size, effort, order and risk, and what the gate
//! needs from it.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::GateCheck;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Estimate {
    /// The app counts the versions; an agent does not send one.
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub notes: String,
    pub features: Vec<FeatureEstimate>,
}

/// A field that is not there yet is None or empty: the gate names it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FeatureEstimate {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub scope_in: String,
    pub scope_out: String,
    pub size: Option<Size>,
    pub effort_hours: Option<u32>,
    pub approach: String,
    pub order: Option<u32>,
    pub depends_on: Vec<String>,
    pub risk: Option<Risk>,
    pub risk_note: String,
    pub built_in: Option<BuiltIn>,
    /// Day numbers count from day 1 of the project.
    pub start_day: Option<u32>,
    pub end_day: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Size {
    S,
    M,
    L,
    XL,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Risk {
    Low,
    Medium,
    High,
}

/// The stage that builds the feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuiltIn {
    Prototype,
    Build,
}

impl FeatureEstimate {
    /// The days are there, start at day 1 or later, and run forward.
    pub fn days_ok(&self) -> bool {
        matches!((self.start_day, self.end_day), (Some(start), Some(end)) if 1 <= start && start <= end)
    }

    /// The first field that the gate needs and that has no usable value.
    pub fn first_missing(&self) -> Option<&'static str> {
        let fields = [
            ("size", self.size.is_some()),
            ("effort", self.effort_hours.is_some()),
            ("approach", !self.approach.trim().is_empty()),
            ("order", self.order.is_some()),
            ("risk", self.risk.is_some()),
            ("days", self.days_ok()),
        ];
        fields.into_iter().find(|(_, ok)| !ok).map(|(name, _)| name)
    }
}

/// What the agent must send. The app sets `version` itself, so the schema does not ask for it.
pub fn estimate_schema() -> Value {
    let text = json!({ "type": "string" });
    let number = json!({ "type": "integer", "minimum": 1 });
    let feature = json!({
        "id": { "type": "string", "minLength": 1 },
        "name": { "type": "string", "minLength": 1 },
        "summary": text, "scope_in": text, "scope_out": text,
        "size": { "type": "string", "enum": ["S", "M", "L", "XL"] },
        "effort_hours": number,
        "approach": text,
        "order": number,
        "depends_on": { "type": "array", "items": text },
        "risk": { "type": "string", "enum": ["low", "medium", "high"] },
        "risk_note": text,
        "built_in": { "type": "string", "enum": ["prototype", "build"] },
        "start_day": number, "end_day": number
    });
    let required: Vec<&String> = feature.as_object().into_iter().flat_map(|o| o.keys()).collect();
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["notes", "features"],
        "properties": {
            "notes": text,
            "features": {
                "type": "array",
                "minItems": 1,
                "items": {
                    "type": "object", "additionalProperties": false, "required": required, "properties": feature
                }
            }
        }
    })
}

pub fn feature_lock_checks(e: Option<&Estimate>) -> Vec<GateCheck> {
    let features = e.map_or(&[][..], |e| e.features.as_slice());
    let listed = !features.is_empty();
    // Without a list, no check passes, and only the first one says what to do.
    let check = |label: &str, needs: Option<String>| GateCheck {
        label: label.to_string(),
        ok: listed && needs.is_none(),
        needs: needs.unwrap_or_default(),
    };

    let missing: Vec<&str> = features.iter().filter_map(FeatureEstimate::first_missing).collect();
    let incomplete = ["size", "effort", "approach", "order", "risk", "days"].into_iter().find_map(|field| {
        let n = missing.iter().filter(|m| **m == field).count();
        let of = features.len();
        (n > 0).then(|| format!("{field} for {n} of {of} feature{}", if of == 1 { "" } else { "s" }))
    });

    // The first feature with an id counts; the check on ids names the others.
    let (mut deps, mut twice) = (BTreeMap::new(), BTreeSet::new());
    for f in features {
        if deps.contains_key(f.id.as_str()) {
            twice.insert(f.id.as_str());
        } else {
            deps.insert(f.id.as_str(), f.depends_on.iter().map(String::as_str).collect::<BTreeSet<_>>());
        }
    }
    let unknown: BTreeSet<&str> =
        features.iter().flat_map(|f| &f.depends_on).map(String::as_str).filter(|d| !deps.contains_key(d)).collect();
    let list = |ids: &BTreeSet<&str>| ids.iter().copied().collect::<Vec<_>>().join(", ");
    let looped = in_loop(deps);
    vec![
        check("Feature list exists", (!listed).then(|| "a feature list".to_string())),
        check("Every feature has size, effort, approach, order, risk and days", incomplete),
        check("Feature ids are unique", (!twice.is_empty()).then(|| format!("a new id for {}", list(&twice)))),
        check(
            "Every dependency is a known feature",
            (!unknown.is_empty()).then(|| format!("a known feature for {}", list(&unknown))),
        ),
        check("No dependency loop", (!looped.is_empty()).then(|| format!("no loop between {}", list(&looped)))),
    ]
}

/// The features that wait for each other: takes away, again and again, each feature that waits for
/// nothing or that nothing waits for.
fn in_loop<'a>(mut deps: BTreeMap<&'a str, BTreeSet<&'a str>>) -> BTreeSet<&'a str> {
    loop {
        let wanted: BTreeSet<&str> = deps.values().flatten().copied().collect();
        let ids: BTreeSet<&str> = deps.keys().copied().collect();
        deps.retain(|id, needs| wanted.contains(id) && needs.iter().any(|d| ids.contains(d)));
        if deps.len() == ids.len() {
            return ids;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn f(id: &str, deps: &[&str]) -> FeatureEstimate {
        FeatureEstimate {
            id: id.into(),
            name: format!("Feature {id}"),
            size: Some(Size::M),
            effort_hours: Some(6),
            approach: "Use the framework.".into(),
            order: Some(1),
            depends_on: deps.iter().map(|d| d.to_string()).collect(),
            risk: Some(Risk::Low),
            built_in: Some(BuiltIn::Build),
            start_day: Some(1),
            end_day: Some(2),
            ..Default::default()
        }
    }

    pub(crate) fn est(features: &[FeatureEstimate]) -> Estimate {
        Estimate { version: 1, notes: String::new(), features: features.to_vec() }
    }

    fn no_size(id: &str) -> FeatureEstimate {
        FeatureEstimate { size: None, ..f(id, &[]) }
    }

    fn checks(features: &[FeatureEstimate]) -> Vec<GateCheck> {
        feature_lock_checks(Some(&est(features)))
    }

    #[test]
    fn complete_list_passes() {
        let c = checks(&[f("f1", &[]), f("f2", &["f1"])]);
        assert!(c.len() == 5 && c.iter().all(|c| c.ok), "{c:?}");
    }

    #[test]
    fn missing_size_named() {
        let c = checks(&[f("f1", &[]), no_size("f2")]);
        assert_eq!((c[1].ok, c[1].needs.as_str()), (false, "size for 1 of 2 features"));
        // The first missing field is the one that it names.
        let late = FeatureEstimate { end_day: None, ..f("f3", &[]) };
        assert_eq!(checks(&[late.clone(), late])[1].needs, "days for 2 of 2 features");
    }

    #[test]
    fn days_must_run_forward() {
        for (start, end) in [(3, 2), (0, 1)] {
            let bad = FeatureEstimate { start_day: Some(start), end_day: Some(end), ..f("f1", &[]) };
            assert_eq!(checks(&[bad])[1].needs, "days for 1 of 1 feature");
        }
    }

    #[test]
    fn duplicate_ids_fail() {
        let c = checks(&[f("f1", &[]), f("f1", &["f1"])]);
        assert!(!c[2].ok && c[2].needs.contains("f1"), "{c:?}");
    }

    #[test]
    fn unknown_dependency_fails() {
        let c = checks(&[f("f1", &["f9"])]);
        assert!(!c[3].ok && c[3].needs.contains("f9") && c[4].ok, "{c:?}");
    }

    #[test]
    fn self_and_cycle_fail() {
        assert!(!checks(&[f("f1", &["f1"])])[4].ok);
        // f3 only leads to the loop; it is not in the loop.
        let c = checks(&[f("f1", &["f2"]), f("f2", &["f1"]), f("f3", &["f1"])]);
        assert!(!c[4].ok && c[4].needs.contains("f1, f2") && !c[4].needs.contains("f3"), "{c:?}");
    }

    #[test]
    fn a_dependency_written_twice_is_no_loop() {
        assert!(checks(&[f("f1", &[]), f("f2", &["f1", "f1"])])[4].ok);
    }

    #[test]
    fn no_list_fails_first_check() {
        for e in [None, Some(est(&[]))] {
            let c = feature_lock_checks(e.as_ref());
            assert!(!c[0].ok && c[0].needs == "a feature list" && c.iter().all(|c| !c.ok), "{c:?}");
        }
    }

    #[test]
    fn json_round_trip_matches_schema_field_names() {
        let e = est(&[f("f1", &[])]);
        let v = serde_json::to_value(&e).unwrap();
        let item = &estimate_schema()["properties"]["features"]["items"];
        let named: Vec<&str> = item["required"].as_array().unwrap().iter().map(|k| k.as_str().unwrap()).collect();
        let feature = v["features"][0].as_object().unwrap();
        assert_eq!(named.len(), feature.len());
        assert!(named.iter().all(|k| feature.contains_key(*k) && item["properties"].get(k).is_some()));
        assert_eq!((&v["features"][0]["size"], &v["features"][0]["built_in"]), (&json!("M"), &json!("build")));
        assert_eq!(serde_json::from_value::<Estimate>(v).unwrap(), e);
        // A file that a person wrote by hand can have holes: the gate names them.
        let e: Estimate = serde_json::from_str(r#"{"version":2,"features":[{"id":"f1","name":"Login"}]}"#).unwrap();
        assert_eq!(feature_lock_checks(Some(&e))[1].needs, "size for 1 of 1 feature");
    }
}
