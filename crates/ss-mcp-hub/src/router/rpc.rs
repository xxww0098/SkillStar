//! JSON-RPC framing for the MCP router's Streamable HTTP endpoint.
//!
//! The router is a pass-through: a downstream `result` is handed back as the
//! bytes-ish JSON the server sent, so fields this crate does not model
//! (`structuredContent`, tool annotations, `_meta`) survive a routed call.

use serde_json::{Value, json};

/// One parsed JSON-RPC message.
///
/// A notification has no `id`; a response from the client has no `method`.
/// The dispatch loop skips both (`super::hub::dispatch`).
#[derive(Debug, Clone)]
pub(crate) struct Message {
    pub id: Option<Value>,
    pub method: Option<String>,
    pub params: Value,
}

/// A parsed request body: one message, or a batch.
#[derive(Debug, Clone)]
pub(crate) struct Batch {
    pub is_batch: bool,
    pub messages: Vec<Message>,
}

#[derive(Debug)]
pub(crate) enum ParseError {
    /// Not JSON at all.
    Syntax(String),
    /// JSON, but not a JSON-RPC message or batch.
    Shape(String),
}

impl ParseError {
    pub(crate) fn response(&self) -> Value {
        let (code, message) = match self {
            Self::Syntax(detail) => (-32700, format!("parse error: {detail}")),
            Self::Shape(detail) => (-32600, format!("invalid request: {detail}")),
        };
        error_response(Value::Null, code, &message)
    }
}

pub(crate) fn parse(body: &[u8]) -> Result<Batch, ParseError> {
    let value: Value =
        serde_json::from_slice(body).map_err(|err| ParseError::Syntax(err.to_string()))?;
    match value {
        Value::Array(items) => {
            if items.is_empty() {
                return Err(ParseError::Shape("an empty batch".into()));
            }
            let messages = items
                .into_iter()
                .map(message_of)
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Batch {
                is_batch: true,
                messages,
            })
        }
        Value::Object(_) => Ok(Batch {
            is_batch: false,
            messages: vec![message_of(value)?],
        }),
        _ => Err(ParseError::Shape(
            "the body is not a JSON object or array".into(),
        )),
    }
}

fn message_of(value: Value) -> Result<Message, ParseError> {
    let Value::Object(mut object) = value else {
        return Err(ParseError::Shape("a batch entry is not an object".into()));
    };
    let id = object.remove("id");
    let method = match object.remove("method") {
        Some(Value::String(method)) => Some(method),
        Some(_) => return Err(ParseError::Shape("method is not a string".into())),
        None => None,
    };
    let params = object.remove("params").unwrap_or(Value::Null);
    Ok(Message { id, method, params })
}

/// A request's error: carried as the JSON-RPC `error` object.
#[derive(Debug)]
pub(crate) struct RpcError {
    pub code: i64,
    pub message: String,
}

impl RpcError {
    pub(crate) fn method_not_found(method: &str) -> Self {
        Self {
            code: -32601,
            message: format!("method not found: {method}"),
        }
    }

    pub(crate) fn invalid_params(message: impl Into<String>) -> Self {
        Self {
            code: -32602,
            message: message.into(),
        }
    }

    pub(crate) fn internal(message: impl Into<String>) -> Self {
        Self {
            code: -32603,
            message: message.into(),
        }
    }

    pub(crate) fn response(&self, id: Value) -> Value {
        error_response(id, self.code, &self.message)
    }
}

pub(crate) fn success(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn error_response(id: Value, code: i64, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message },
    })
}
