mod support;
use litegrep_core::config::*;
use serde_json::{json, Value};
use std::fs;
#[test]
fn migrate_roundtrip_and_reject_invalid_replacements() {
    let base: Value = serde_json::from_str(include_str!(
        "../../../qa/fixtures/config/prototype-v1.json"
    ))
    .unwrap();
    let mut v = base.clone();
    v["future"] = json!(44);
    v["keywords"][0]["description"] = json!("custom");
    v["settings"]["palette"] = json!(["a"]);
    let c = parse_config(&format!("\u{feff}{v}")).unwrap();
    assert_eq!(c.settings.font_size_px, 13);
    assert_eq!(c.terms(), ["ERROR", "WARN", "timeout"]);
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("settings.json");
    save_atomic(&path, &c).unwrap();
    let disk = fs::read_to_string(&path).unwrap();
    let next = parse_config(&disk).unwrap();
    let actual = serde_json::to_value(next).unwrap();
    v["settings"]["fontSizePx"] = json!(13);
    assert_eq!(actual, v);
    support::evidence("roundtrip.json", &actual);
    support::evidence("migration.json", json!({"old":base,"migrated":actual}));
    let mut rejected = Vec::new();
    for (ptr, value) in [
        ("/version", json!(2)),
        ("/settings/maxThreads", json!(0)),
        ("/keywords/0/children", Value::Null),
        ("/keywords/0/name", json!("🙂".repeat(51))),
    ] {
        let mut bad = base.clone();
        *bad.pointer_mut(ptr).unwrap() = value;
        rejected.push(parse_config(&bad.to_string()).unwrap_err().to_string());
    }
    rejected.push(parse_config("{").unwrap_err().to_string());
    assert!(save_atomic(tmp.path(), &c).is_err());
    assert_eq!(fs::read_to_string(path).unwrap(), disk);
    support::evidence("rejected-imports.json", rejected);
}
