//! JSON-RPC 2.0 message types. One message per line on every transport.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A call. Without `id` it is a notification and gets no response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub jsonrpc: String,
    pub method: String,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub params: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Value>,
}

impl Request {
    pub fn new(id: u64, method: impl Into<String>, params: Value) -> Self {
        Self {
            jsonrpc: "2.0".into(),
            method: method.into(),
            params,
            id: Some(Value::from(id)),
        }
    }
}

/// Standard JSON-RPC error numbers.
pub mod codes {
    pub const PARSE_ERROR: i64 = -32700;
    pub const INVALID_REQUEST: i64 = -32600;
    pub const METHOD_NOT_FOUND: i64 = -32601;
    pub const INVALID_PARAMS: i64 = -32602;
    pub const INTERNAL_ERROR: i64 = -32603;
    /// A normal, expected refusal by the game (e.g. a rejected command or unknown id).
    pub const GAME_ERROR: i64 = -32000;
}

/// Error object. `data.code` always carries the fixed `E-<SYSTEM>-<NUMBER>` code (or the
/// reject code of the game), so callers never need to parse `message`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl RpcError {
    pub fn new(code: i64, error_code: &str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: Some(serde_json::json!({ "code": error_code })),
        }
    }

    pub fn parse(message: impl Into<String>) -> Self {
        Self::new(codes::PARSE_ERROR, "E-RPC-0001", message)
    }

    pub fn invalid_request(message: impl Into<String>) -> Self {
        Self::new(codes::INVALID_REQUEST, "E-RPC-0002", message)
    }

    pub fn method_not_found(method: &str) -> Self {
        Self::new(
            codes::METHOD_NOT_FOUND,
            "E-RPC-0003",
            format!("unknown method {method}"),
        )
    }

    pub fn invalid_params(message: impl Into<String>) -> Self {
        Self::new(codes::INVALID_PARAMS, "E-RPC-0004", message)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(codes::INTERNAL_ERROR, "E-RPC-0005", message)
    }

    /// An expected refusal with the game's own code, e.g. `vehicle.buy.insufficient_funds`.
    pub fn game(error_code: &str, message: impl Into<String>) -> Self {
        Self::new(codes::GAME_ERROR, error_code, message)
    }

    /// Adds a field to `data`.
    pub fn with(mut self, key: &str, value: impl Into<Value>) -> Self {
        let data = self
            .data
            .get_or_insert_with(|| Value::Object(Default::default()));
        if let Value::Object(map) = data {
            map.insert(key.to_owned(), value.into());
        }
        self
    }

    /// The fixed error code from `data.code`, if present.
    pub fn error_code(&self) -> Option<&str> {
        self.data.as_ref()?.get("code")?.as_str()
    }
}

impl std::fmt::Display for RpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.error_code() {
            Some(code) => write!(f, "{code}: {}", self.message),
            None => write!(f, "{}: {}", self.code, self.message),
        }
    }
}

impl std::error::Error for RpcError {}

/// Answer to a request with an id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Response {
    pub jsonrpc: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcError>,
    /// `null` when the request could not even be read.
    pub id: Value,
}

impl Response {
    pub fn ok(id: Value, result: Value) -> Self {
        Self {
            jsonrpc: "2.0".into(),
            result: Some(result),
            error: None,
            id,
        }
    }

    pub fn err(id: Value, error: RpcError) -> Self {
        Self {
            jsonrpc: "2.0".into(),
            result: None,
            error: Some(error),
            id,
        }
    }

    pub fn into_result(self) -> Result<Value, RpcError> {
        match (self.result, self.error) {
            (_, Some(error)) => Err(error),
            (Some(result), None) => Ok(result),
            (None, None) => Ok(Value::Null),
        }
    }
}

/// One incoming line: a single request or a batch.
#[derive(Debug)]
pub enum Incoming {
    Single(Result<Request, Box<Response>>),
    Batch(Vec<Result<Request, Box<Response>>>),
}

/// Reads one line. Malformed input turns into the error response that must be sent back.
pub fn parse_line(line: &str) -> Incoming {
    let value: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(err) => {
            return Incoming::Single(Err(Box::new(Response::err(
                Value::Null,
                RpcError::parse(err.to_string()),
            ))));
        }
    };
    match value {
        Value::Array(items) if items.is_empty() => Incoming::Single(Err(Box::new(Response::err(
            Value::Null,
            RpcError::invalid_request("empty batch"),
        )))),
        Value::Array(items) => Incoming::Batch(items.into_iter().map(parse_value).collect()),
        other => Incoming::Single(parse_value(other)),
    }
}

fn parse_value(value: Value) -> Result<Request, Box<Response>> {
    let id = value.get("id").cloned().unwrap_or(Value::Null);
    let request: Request = serde_json::from_value(value).map_err(|err| {
        Box::new(Response::err(
            id.clone(),
            RpcError::invalid_request(err.to_string()),
        ))
    })?;
    if request.jsonrpc != "2.0" {
        return Err(Box::new(Response::err(
            id,
            RpcError::invalid_request("jsonrpc must be \"2.0\""),
        )));
    }
    Ok(request)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_requests_notifications_and_batches() {
        let Incoming::Single(Ok(req)) =
            parse_line(r#"{"jsonrpc":"2.0","method":"log.tail","id":1}"#)
        else {
            panic!("expected request");
        };
        assert_eq!(
            (req.method.as_str(), req.params.is_null()),
            ("log.tail", true)
        );
        let Incoming::Single(Ok(note)) = parse_line(r#"{"jsonrpc":"2.0","method":"x"}"#) else {
            panic!("expected notification");
        };
        assert!(note.id.is_none());
        let Incoming::Batch(items) =
            parse_line(r#"[{"jsonrpc":"2.0","method":"a","id":1},{"foo":1}]"#)
        else {
            panic!("expected batch");
        };
        assert!(items[0].is_ok() && items[1].is_err());
    }

    #[test]
    fn bad_input_maps_to_fixed_codes() {
        let Incoming::Single(Err(resp)) = parse_line("{nope") else {
            panic!()
        };
        assert_eq!(resp.error.unwrap().error_code(), Some("E-RPC-0001"));
        let Incoming::Single(Err(resp)) = parse_line(r#"{"jsonrpc":"1.0","method":"a","id":7}"#)
        else {
            panic!()
        };
        assert_eq!(resp.id, 7);
        assert_eq!(resp.error.unwrap().error_code(), Some("E-RPC-0002"));
    }

    #[test]
    fn all_rpc_error_codes_are_in_the_catalog() {
        let catalog = telemetry::Catalog::builtin();
        for err in [
            RpcError::parse(""),
            RpcError::invalid_request(""),
            RpcError::method_not_found(""),
            RpcError::invalid_params(""),
            RpcError::internal(""),
        ] {
            assert!(catalog.contains(err.error_code().unwrap()), "{err}");
        }
    }
}
