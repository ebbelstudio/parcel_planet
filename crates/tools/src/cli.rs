//! Argument handling of pp-cli, separate from I/O so that it can be tested.

use serde_json::{Map, Value};

/// Turns `key=value` and `--key value` pairs into a params object. Values that parse as JSON
/// (numbers, booleans, objects, quoted strings) keep their type; everything else is a string.
/// `--params '{...}'` sets the whole object; later pairs are merged into it.
pub fn parse_params(args: &[String]) -> Result<Value, String> {
    let mut params = Map::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let (key, raw) = if let Some(flag) = arg.strip_prefix("--") {
            match flag.split_once('=') {
                Some((key, value)) => (key.to_owned(), value.to_owned()),
                None => {
                    let value = iter
                        .next()
                        .ok_or_else(|| format!("--{flag} needs a value"))?;
                    (flag.to_owned(), value.clone())
                }
            }
        } else if let Some((key, value)) = arg.split_once('=') {
            (key.to_owned(), value.to_owned())
        } else {
            return Err(format!("expected key=value or --key value, got {arg:?}"));
        };
        if key.is_empty() {
            return Err(format!("empty key in {arg:?}"));
        }
        if key == "params" {
            match serde_json::from_str(&raw) {
                Ok(Value::Object(object)) => params.extend(object),
                _ => return Err("--params must be a JSON object".to_owned()),
            }
        } else {
            params.insert(key.replace('-', "_"), parse_value(&raw));
        }
    }
    Ok(if params.is_empty() {
        Value::Null
    } else {
        Value::Object(params)
    })
}

fn parse_value(raw: &str) -> Value {
    serde_json::from_str(raw).unwrap_or_else(|_| Value::String(raw.to_owned()))
}

/// One line of a script: `method`, `method key=value ...` or `method {json}`.
/// Empty lines and lines starting with `#` are skipped (`None`).
pub fn parse_script_line(line: &str) -> Result<Option<(String, Value)>, String> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return Ok(None);
    }
    let (method, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let rest = rest.trim();
    let params = if rest.starts_with('{') {
        serde_json::from_str(rest).map_err(|err| format!("{method}: {err}"))?
    } else {
        let args: Vec<String> = rest.split_whitespace().map(str::to_owned).collect();
        parse_params(&args)?
    };
    Ok(Some((method.to_owned(), params)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn params_from_pairs_and_flags() {
        let params = parse_params(&strings(&[
            "--firm",
            "1",
            "name=Karlsen",
            "dry-run=true",
            "--min-level=error",
        ]))
        .unwrap();
        assert_eq!(
            params,
            json!({"firm": 1, "name": "Karlsen", "dry_run": true, "min_level": "error"})
        );
        assert_eq!(parse_params(&[]).unwrap(), Value::Null);
        let merged = parse_params(&strings(&["--params", r#"{"a":[1,2]}"#, "b=2"])).unwrap();
        assert_eq!(merged, json!({"a": [1, 2], "b": 2}));
        assert!(parse_params(&strings(&["--firm"])).is_err());
        assert!(parse_params(&strings(&["oops"])).is_err());
        assert!(parse_params(&strings(&["--params", "[1]"])).is_err());
    }

    #[test]
    fn script_lines() {
        assert_eq!(parse_script_line("  # comment").unwrap(), None);
        assert_eq!(
            parse_script_line("perf.stats").unwrap(),
            Some(("perf.stats".into(), Value::Null))
        );
        assert_eq!(
            parse_script_line(r#"time.advance {"ticks": 100}"#).unwrap(),
            Some(("time.advance".into(), json!({"ticks": 100})))
        );
        assert_eq!(
            parse_script_line("log.tail limit=5 min_level=warn").unwrap(),
            Some(("log.tail".into(), json!({"limit": 5, "min_level": "warn"})))
        );
        assert!(parse_script_line("x {bad").is_err());
    }
}
