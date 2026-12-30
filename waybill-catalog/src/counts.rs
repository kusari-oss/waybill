//! Summing two count objects, as readers merge their coverage records when
//! two entries fold into one.

/// Add every number in two JSON objects of the same shape. `None` when the
/// shapes differ or a leaf is not a non-negative integer: the caller then
/// keeps the parent's value (R8).
pub fn sum_counts(a: &str, b: &str) -> Option<String> {
    fn add(a: &serde_json::Value, b: &serde_json::Value) -> Option<serde_json::Value> {
        match (a, b) {
            (serde_json::Value::Object(x), serde_json::Value::Object(y)) => {
                if x.len() != y.len() || x.keys().any(|k| !y.contains_key(k)) {
                    return None;
                }
                let mut out = serde_json::Map::new();
                for (k, v) in x {
                    out.insert(k.clone(), add(v, y.get(k)?)?);
                }
                Some(serde_json::Value::Object(out))
            }
            (serde_json::Value::Number(x), serde_json::Value::Number(y)) => {
                Some(serde_json::Value::from(x.as_u64()?.checked_add(y.as_u64()?)?))
            }
            _ => None,
        }
    }
    let a: serde_json::Value = serde_json::from_str(a).ok()?;
    let b: serde_json::Value = serde_json::from_str(b).ok()?;
    if !a.is_object() {
        return None;
    }
    add(&a, &b).map(|v| v.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn count_objects_sum() {
        assert_eq!(
            sum_counts(r#"{"a":1,"b":{"c":2}}"#, r#"{"b":{"c":3},"a":4}"#).as_deref(),
            Some(r#"{"a":5,"b":{"c":5}}"#)
        );
        assert_eq!(sum_counts(r#"{"a":1}"#, r#"{"b":1}"#), None, "different keys");
        assert_eq!(sum_counts(r#"{"a":"x"}"#, r#"{"a":"x"}"#), None, "a non-number leaf");
        assert_eq!(sum_counts("3", "4"), None, "not an object");
    }
}
