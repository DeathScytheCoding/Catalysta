//! A small JSON-schema checker for tool arguments.
//!
//! Tool parameter schemas use a deliberate subset of JSON Schema: an `object`
//! with `properties`, `required`, and `additionalProperties: false`, whose
//! properties have a `type` of `string`, `integer`, `number`, `boolean`,
//! `array` (with `items`), or `object`, and optionally `enum` or `minimum`.
//! Checking this subset needs no dependency and gives the model a precise
//! error message to correct its call with.

use serde_json::Value;

/// Check `args` against `schema`. Returns a message naming the first problem.
pub fn validate(schema: &Value, args: &Value) -> Result<(), String> {
    check(schema, args, "arguments")
}

fn check(schema: &Value, value: &Value, at: &str) -> Result<(), String> {
    if let Some(allowed) = schema.get("enum").and_then(Value::as_array) {
        if !allowed.contains(value) {
            return Err(format!(
                "{at} must be one of {}",
                Value::Array(allowed.clone())
            ));
        }
    }
    let Some(kind) = schema.get("type").and_then(Value::as_str) else {
        return Ok(());
    };
    let type_ok = match kind {
        "object" => value.is_object(),
        "string" => value.is_string(),
        "integer" => value.is_i64() || value.is_u64(),
        "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        "array" => value.is_array(),
        _ => true,
    };
    if !type_ok {
        return Err(format!("{at} must be {} {kind}", article(kind)));
    }
    if let (Some(min), Some(n)) = (
        schema.get("minimum").and_then(Value::as_f64),
        value.as_f64(),
    ) {
        if n < min {
            return Err(format!("{at} must be at least {min}"));
        }
    }
    match kind {
        "object" => check_object(schema, value, at),
        "array" => {
            if let Some(items) = schema.get("items") {
                for (i, item) in value.as_array().into_iter().flatten().enumerate() {
                    check(items, item, &format!("{at}[{i}]"))?;
                }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn check_object(schema: &Value, value: &Value, at: &str) -> Result<(), String> {
    let object = value.as_object().expect("type checked");
    let properties = schema.get("properties").and_then(Value::as_object);
    for name in schema
        .get("required")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if !object.contains_key(name) {
            return Err(format!("{at} is missing the required field `{name}`"));
        }
    }
    let closed = schema.get("additionalProperties") == Some(&Value::Bool(false));
    for (name, field) in object {
        match properties.and_then(|p| p.get(name)) {
            Some(field_schema) => check(field_schema, field, &format!("`{name}`"))?,
            None if closed => {
                let known: Vec<&str> = properties
                    .map(|p| p.keys().map(String::as_str).collect())
                    .unwrap_or_default();
                return Err(format!(
                    "{at} has an unknown field `{name}`; allowed fields: {}",
                    known.join(", ")
                ));
            }
            None => {}
        }
    }
    Ok(())
}

fn article(kind: &str) -> &'static str {
    if kind.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn schema() -> Value {
        json!({
            "type": "object",
            "properties": {
                "path": { "type": "string" },
                "start": { "type": "integer", "minimum": 1 },
                "mode": { "type": "string", "enum": ["a", "b"] },
                "globs": { "type": "array", "items": { "type": "string" } }
            },
            "required": ["path"],
            "additionalProperties": false
        })
    }

    #[test]
    fn accepts_valid_arguments() {
        assert!(validate(&schema(), &json!({"path": "x", "start": 3, "mode": "a"})).is_ok());
        assert!(validate(&schema(), &json!({"path": "x", "globs": ["*.rs"]})).is_ok());
    }

    #[test]
    fn reports_the_first_problem_precisely() {
        let s = schema();
        assert_eq!(
            validate(&s, &json!({})).unwrap_err(),
            "arguments is missing the required field `path`"
        );
        assert_eq!(
            validate(&s, &json!({"path": 3})).unwrap_err(),
            "`path` must be a string"
        );
        assert_eq!(
            validate(&s, &json!({"path": "x", "start": 0})).unwrap_err(),
            "`start` must be at least 1"
        );
        assert_eq!(
            validate(&s, &json!({"path": "x", "start": 1.5})).unwrap_err(),
            "`start` must be an integer"
        );
        assert!(validate(&s, &json!({"path": "x", "mode": "c"}))
            .unwrap_err()
            .contains("must be one of"));
        assert_eq!(
            validate(&s, &json!({"path": "x", "globs": [1]})).unwrap_err(),
            "`globs`[0] must be a string"
        );
        assert!(validate(&s, &json!({"path": "x", "extra": 1}))
            .unwrap_err()
            .contains("unknown field `extra`"));
        assert_eq!(
            validate(&s, &json!("text")).unwrap_err(),
            "arguments must be an object"
        );
    }
}
