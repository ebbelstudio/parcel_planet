//! Method table: maps method names to handlers on a host context `C`.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::rpc::{Incoming, Request, Response, RpcError, parse_line};

/// Gets the called method name too, so that one handler can serve a whole prefix.
type Handler<C> = Box<dyn Fn(&mut C, &str, Value) -> Result<Value, RpcError> + Send>;

struct Method<C> {
    summary: &'static str,
    handler: Handler<C>,
}

/// What `rpc.methods` returns per method.
#[derive(Debug, Clone, Serialize, serde::Deserialize, PartialEq)]
pub struct MethodInfo {
    pub name: String,
    pub summary: String,
}

/// Dispatches requests to handlers. The context `C` is the host's state (game session,
/// event feed, telemetry); each program builds one router at start.
pub struct Router<C> {
    methods: BTreeMap<String, Method<C>>,
    /// Handlers for whole families such as `query.*`, keyed by prefix including the dot.
    prefixes: BTreeMap<String, Method<C>>,
    on_call: Option<CallHook<C>>,
    on_panic: Option<PanicHandler<C>>,
}

type PanicHandler<C> = Box<dyn Fn(&mut C, RpcError) -> RpcError + Send>;
type CallHook<C> = Box<dyn Fn(&mut C, &str, &Value) + Send>;

impl<C> Default for Router<C> {
    fn default() -> Self {
        Self {
            methods: BTreeMap::new(),
            prefixes: BTreeMap::new(),
            on_call: None,
            on_panic: None,
        }
    }
}

impl<C> Router<C> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Runs after a handler panicked: the host can mark its state as broken and add the
    /// crash report folder to the error.
    pub fn on_panic(&mut self, handler: impl Fn(&mut C, RpcError) -> RpcError + Send + 'static) {
        self.on_panic = Some(Box::new(handler));
    }

    /// Runs before every handler, e.g. to remember the call for a crash report.
    pub fn on_call(&mut self, hook: impl Fn(&mut C, &str, &Value) + Send + 'static) {
        self.on_call = Some(Box::new(hook));
    }

    /// Serves every method starting with `prefix` (e.g. `query.`) that has no own handler.
    /// The handler gets the full method name.
    pub fn prefix(
        &mut self,
        prefix: &str,
        summary: &'static str,
        handler: impl Fn(&mut C, &str, Value) -> Result<Value, RpcError> + Send + 'static,
    ) -> &mut Self {
        assert!(prefix.ends_with('.'), "prefix {prefix} must end with a dot");
        let previous = self.prefixes.insert(
            prefix.to_owned(),
            Method {
                summary,
                handler: Box::new(handler),
            },
        );
        assert!(previous.is_none(), "prefix {prefix} registered twice");
        self
    }

    /// Registers a handler on raw JSON params. Registering a name twice is a programming error.
    pub fn raw(
        &mut self,
        name: &str,
        summary: &'static str,
        handler: impl Fn(&mut C, Value) -> Result<Value, RpcError> + Send + 'static,
    ) -> &mut Self {
        let previous = self.methods.insert(
            name.to_owned(),
            Method {
                summary,
                handler: Box::new(move |ctx: &mut C, _: &str, params| handler(ctx, params)),
            },
        );
        assert!(previous.is_none(), "method {name} registered twice");
        self
    }

    /// Registers a handler with typed params and result. Missing params count as `{}`.
    pub fn typed<P, R>(
        &mut self,
        name: &str,
        summary: &'static str,
        handler: impl Fn(&mut C, P) -> Result<R, RpcError> + Send + 'static,
    ) -> &mut Self
    where
        P: DeserializeOwned,
        R: Serialize,
    {
        self.raw(name, summary, move |ctx, params| {
            let params = if params.is_null() {
                Value::Object(Default::default())
            } else {
                params
            };
            let params: P = serde_json::from_value(params)
                .map_err(|err| RpcError::invalid_params(err.to_string()))?;
            let result = handler(ctx, params)?;
            serde_json::to_value(result).map_err(|err| RpcError::internal(err.to_string()))
        })
    }

    pub fn contains(&self, name: &str) -> bool {
        self.find(name).is_some()
    }

    fn find(&self, name: &str) -> Option<&Method<C>> {
        self.methods.get(name).or_else(|| {
            self.prefixes
                .iter()
                .rev()
                .find(|(prefix, _)| name.len() > prefix.len() && name.starts_with(prefix.as_str()))
                .map(|(_, method)| method)
        })
    }

    pub fn methods(&self) -> Vec<MethodInfo> {
        self.methods
            .iter()
            .map(|(name, method)| MethodInfo {
                name: name.clone(),
                summary: method.summary.to_owned(),
            })
            .chain(self.prefixes.iter().map(|(prefix, method)| MethodInfo {
                name: format!("{prefix}*"),
                summary: method.summary.to_owned(),
            }))
            .chain(std::iter::once(MethodInfo {
                name: "rpc.methods".into(),
                summary: "List all methods of this program.".into(),
            }))
            .collect()
    }

    /// Runs one request. Returns `None` for notifications. A panicking handler is turned into
    /// an `E-RPC-0005` error; the panic hook has already written the crash report by then.
    pub fn handle(&self, ctx: &mut C, request: Request) -> Option<Response> {
        let id = request.id.clone();
        let result = self.call(ctx, &request.method, request.params);
        if let Err(err) = &result {
            tracing::debug!(system = "rpc", method = %request.method, error = %err, "request failed");
        }
        let id = id?;
        Some(match result {
            Ok(value) => Response::ok(id, value),
            Err(err) => Response::err(id, err),
        })
    }

    /// Calls a method directly, without the JSON-RPC envelope.
    pub fn call(&self, ctx: &mut C, method: &str, params: Value) -> Result<Value, RpcError> {
        if method == "rpc.methods" {
            return serde_json::to_value(self.methods())
                .map_err(|err| RpcError::internal(err.to_string()));
        }
        let Some(entry) = self.find(method) else {
            return Err(RpcError::method_not_found(method));
        };
        if let Some(hook) = &self.on_call {
            hook(ctx, method, &params);
        }
        match catch_unwind(AssertUnwindSafe(|| (entry.handler)(ctx, method, params))) {
            Ok(result) => result,
            Err(_) => {
                let err =
                    RpcError::internal(format!("method {method} panicked")).with("crashed", true);
                Err(match &self.on_panic {
                    Some(handler) => handler(ctx, err),
                    None => err,
                })
            }
        }
    }

    /// Handles one raw line and returns the line to send back, if any.
    pub fn handle_line(&self, ctx: &mut C, line: &str) -> Option<String> {
        let line = line.trim();
        if line.is_empty() {
            return None;
        }
        let one = |ctx: &mut C, item: Result<Request, Box<Response>>| match item {
            Ok(request) => self.handle(ctx, request),
            Err(response) => Some(*response),
        };
        let output = match parse_line(line) {
            Incoming::Single(item) => serde_json::to_string(&one(ctx, item)?),
            Incoming::Batch(items) => {
                let responses: Vec<Response> = items
                    .into_iter()
                    .filter_map(|item| one(ctx, item))
                    .collect();
                if responses.is_empty() {
                    return None;
                }
                serde_json::to_string(&responses)
            }
        };
        // Serializing our own response types cannot fail.
        output.ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct AddParams {
        a: i64,
        b: i64,
    }

    fn router() -> Router<i64> {
        let mut router = Router::new();
        router
            .typed(
                "math.add",
                "Add two numbers.",
                |total: &mut i64, p: AddParams| {
                    *total += p.a + p.b;
                    Ok(*total)
                },
            )
            .raw("test.panic", "Panics.", |_, _| panic!("handler panic"));
        router
    }

    #[test]
    fn dispatches_and_keeps_state() {
        let router = router();
        let mut total = 0;
        let out = router.handle_line(
            &mut total,
            r#"{"jsonrpc":"2.0","method":"math.add","params":{"a":2,"b":3},"id":1}"#,
        );
        assert_eq!(out.unwrap(), r#"{"jsonrpc":"2.0","result":5,"id":1}"#);
        assert_eq!(total, 5);
        // Notification: runs, but no answer.
        assert!(
            router
                .handle_line(
                    &mut total,
                    r#"{"jsonrpc":"2.0","method":"math.add","params":{"a":1,"b":1}}"#
                )
                .is_none()
        );
        assert_eq!(total, 7);
    }

    #[test]
    fn errors_carry_fixed_codes() {
        let router = router();
        let mut total = 0;
        let code = |line: &str, total: &mut i64| {
            let out = router.handle_line(total, line).unwrap();
            let resp: Response = serde_json::from_str(&out).unwrap();
            resp.error.unwrap().error_code().unwrap().to_owned()
        };
        assert_eq!(
            code(r#"{"jsonrpc":"2.0","method":"nope","id":1}"#, &mut total),
            "E-RPC-0003"
        );
        assert_eq!(
            code(
                r#"{"jsonrpc":"2.0","method":"math.add","params":{"a":1},"id":1}"#,
                &mut total
            ),
            "E-RPC-0004"
        );
        assert_eq!(
            code(
                r#"{"jsonrpc":"2.0","method":"test.panic","id":1}"#,
                &mut total
            ),
            "E-RPC-0005"
        );
    }

    #[test]
    fn batch_and_method_list() {
        let router = router();
        let mut total = 0;
        let out = router
            .handle_line(
                &mut total,
                r#"[{"jsonrpc":"2.0","method":"math.add","params":{"a":1,"b":1},"id":1},{"jsonrpc":"2.0","method":"rpc.methods","id":2}]"#,
            )
            .unwrap();
        let responses: Vec<Response> = serde_json::from_str(&out).unwrap();
        assert_eq!(responses.len(), 2);
        let methods: Vec<MethodInfo> =
            serde_json::from_value(responses[1].result.clone().unwrap()).unwrap();
        let names: Vec<&str> = methods.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["math.add", "test.panic", "rpc.methods"]);
    }

    #[test]
    fn panic_handler_sees_state_and_extends_error() {
        let mut router = router();
        router.on_panic(|total: &mut i64, err| {
            *total = -1;
            err.with("report", "crashes/x")
        });
        let mut total = 0;
        let err = router
            .call(&mut total, "test.panic", serde_json::Value::Null)
            .unwrap_err();
        assert_eq!(total, -1);
        assert_eq!(err.data.unwrap()["report"], "crashes/x");
    }

    #[test]
    fn prefix_handlers_and_call_hook() {
        let mut router = router();
        router.prefix("query.", "Queries.", |_, method, _| {
            Ok(serde_json::json!(method))
        });
        router.on_call(|total: &mut i64, method, _| {
            if method.starts_with("query.") {
                *total += 100;
            }
        });
        let mut total = 0;
        let result = router.call(&mut total, "query.firm.finances", serde_json::Value::Null);
        assert_eq!(result.unwrap(), "query.firm.finances");
        assert_eq!(total, 100);
        assert!(
            router
                .call(&mut total, "query.", serde_json::Value::Null)
                .is_err()
        );
        assert!(router.contains("query.x") && !router.contains("queryx"));
        let names: Vec<String> = router.methods().into_iter().map(|m| m.name).collect();
        assert!(names.contains(&"query.*".to_owned()));
    }
}
