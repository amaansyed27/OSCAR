//! Tool calling across provider families. OSCAR speaks one form (OpenAI-style messages with
//! `tool_calls` and `tool` results) and translates at the edge.
use super::Protocol;
use serde::Serialize;
use serde_json::{json, Map, Value};

/// A tool the model may call, described by a JSON schema.
#[derive(Clone, Debug, Serialize)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub parameters: Value,
}

/// A call the model made.
#[derive(Clone, Debug, Default, Serialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    /// JSON text, as the model wrote it.
    pub arguments: String,
}

/// A piece of a call arriving in a stream.
#[derive(Clone, Debug, Default)]
pub struct CallDelta {
    pub index: usize,
    pub id: Option<String>,
    pub name: Option<String>,
    pub arguments: String,
}

pub fn supports_tools(protocol: Protocol) -> bool {
    matches!(
        protocol,
        Protocol::OpenAi | Protocol::Anthropic | Protocol::Gemini | Protocol::Ollama
    )
}

/// Joins streamed pieces into whole calls.
pub fn assemble(calls: &mut Vec<ToolCall>, delta: CallDelta) {
    while calls.len() <= delta.index {
        calls.push(ToolCall::default());
    }
    let call = &mut calls[delta.index];
    if let Some(id) = delta.id.filter(|i| !i.is_empty()) {
        call.id = id;
    }
    if let Some(name) = delta.name.filter(|n| !n.is_empty()) {
        call.name = name;
    }
    call.arguments.push_str(&delta.arguments);
}

/// Every call has an id and a name; arguments default to an empty object.
pub fn finish(calls: Vec<ToolCall>) -> Vec<ToolCall> {
    calls
        .into_iter()
        .enumerate()
        .filter(|(_, c)| !c.name.is_empty())
        .map(|(i, mut c)| {
            if c.id.is_empty() {
                c.id = format!("call_{i}");
            }
            if c.arguments.trim().is_empty() {
                c.arguments = "{}".into();
            }
            c
        })
        .collect()
}

/// The assistant message that records calls, in OSCAR's own form.
pub fn assistant_calls(text: &str, calls: &[ToolCall]) -> Value {
    json!({
        "role": "assistant",
        "content": text,
        "tool_calls": calls.iter().map(|c| json!({
            "id": c.id, "type": "function",
            "function": {"name": c.name, "arguments": c.arguments}
        })).collect::<Vec<_>>(),
    })
}

pub fn tool_result(call: &ToolCall, content: &str) -> Value {
    json!({"role": "tool", "tool_call_id": call.id, "name": call.name, "content": content})
}

fn arguments(call: &Value) -> Value {
    let raw = &call["function"]["arguments"];
    raw.as_str()
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_else(|| {
            if raw.is_object() {
                raw.clone()
            } else {
                json!({})
            }
        })
}

/// Adds tools and translates tool turns for one protocol.
pub fn apply(protocol: Protocol, body: &mut Value, tools: &[ToolSpec]) {
    if tools.is_empty() {
        return;
    }
    match protocol {
        Protocol::Anthropic => {
            body["tools"] = json!(tools
                .iter()
                .map(|t| json!({
                    "name": t.name, "description": t.description, "input_schema": t.parameters
                }))
                .collect::<Vec<_>>());
        }
        Protocol::Gemini => {
            body["tools"] = json!([{"functionDeclarations": tools.iter().map(|t| json!({
                "name": t.name, "description": t.description, "parameters": t.parameters
            })).collect::<Vec<_>>()}]);
        }
        _ => {
            body["tools"] = json!(tools.iter().map(|t| json!({
                "type": "function",
                "function": {"name": t.name, "description": t.description, "parameters": t.parameters}
            })).collect::<Vec<_>>());
        }
    }
}

/// Anthropic: calls are `tool_use` blocks; results are `tool_result` blocks in a user turn.
pub fn anthropic_messages(messages: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for m in messages {
        if m["role"] == "tool" {
            let block = json!({"type": "tool_result", "tool_use_id": m["tool_call_id"], "content": m["content"]});
            match out.last_mut() {
                Some(last) if last["role"] == "user" && last["content"].is_array() => {
                    last["content"].as_array_mut().unwrap().push(block)
                }
                _ => out.push(json!({"role": "user", "content": [block]})),
            }
        } else if let Some(calls) = m["tool_calls"].as_array() {
            let mut blocks = vec![];
            if let Some(text) = m["content"].as_str().filter(|t| !t.is_empty()) {
                blocks.push(json!({"type": "text", "text": text}));
            }
            for c in calls {
                blocks.push(json!({"type": "tool_use", "id": c["id"], "name": c["function"]["name"], "input": arguments(c)}));
            }
            out.push(json!({"role": "assistant", "content": blocks}));
        } else {
            out.push(m.clone());
        }
    }
    out
}

/// Gemini: calls are `functionCall` parts; results are `functionResponse` parts.
pub fn gemini_parts(m: &Value) -> Option<(String, Vec<Value>)> {
    if m["role"] == "tool" {
        let part =
            json!({"functionResponse": {"name": m["name"], "response": {"content": m["content"]}}});
        return Some(("user".into(), vec![part]));
    }
    let calls = m["tool_calls"].as_array()?;
    let mut parts = vec![];
    if let Some(text) = m["content"].as_str().filter(|t| !t.is_empty()) {
        parts.push(json!({"text": text}));
    }
    for c in calls {
        parts.push(json!({"functionCall": {"name": c["function"]["name"], "args": arguments(c)}}));
    }
    Some(("model".into(), parts))
}

/// Ollama wants call arguments as objects.
pub fn ollama_message(m: &mut Value) {
    if let Some(calls) = m["tool_calls"].as_array_mut() {
        for c in calls {
            let args = arguments(c);
            c["function"]["arguments"] = args;
        }
    }
}

/// The call pieces in one streamed event.
pub fn deltas(protocol: Protocol, v: &Value) -> Vec<CallDelta> {
    let text = |v: &Value| match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    };
    match protocol {
        Protocol::Anthropic => {
            let index = v["index"].as_u64().unwrap_or(0) as usize;
            if v["type"] == "content_block_start" && v["content_block"]["type"] == "tool_use" {
                let block = &v["content_block"];
                return vec![CallDelta {
                    index,
                    id: block["id"].as_str().map(String::from),
                    name: block["name"].as_str().map(String::from),
                    arguments: String::new(),
                }];
            }
            if v["delta"]["type"] == "input_json_delta" {
                return vec![CallDelta {
                    index,
                    arguments: text(&v["delta"]["partial_json"]),
                    ..Default::default()
                }];
            }
            vec![]
        }
        Protocol::Gemini => v["candidates"][0]["content"]["parts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| p["functionCall"].is_object())
            .enumerate()
            .map(|(index, p)| CallDelta {
                index,
                id: None,
                name: p["functionCall"]["name"].as_str().map(String::from),
                arguments: text(&p["functionCall"]["args"]),
            })
            .collect(),
        Protocol::Ollama => v["message"]["tool_calls"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(index, c)| CallDelta {
                index,
                id: None,
                name: c["function"]["name"].as_str().map(String::from),
                arguments: text(&c["function"]["arguments"]),
            })
            .collect(),
        _ => v["choices"][0]["delta"]["tool_calls"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(i, c)| CallDelta {
                index: c["index"].as_u64().map_or(i, |n| n as usize),
                id: c["id"].as_str().map(String::from),
                name: c["function"]["name"].as_str().map(String::from),
                arguments: text(&c["function"]["arguments"]),
            })
            .collect(),
    }
}

/// Tool use ended the turn, which some providers report as a stop of its own.
pub fn stopped_for_tools(v: &Value) -> bool {
    v["choices"][0]["finish_reason"] == "tool_calls" || v["delta"]["stop_reason"] == "tool_use"
}

pub fn object(properties: &[(&str, &str, &str)], required: &[&str]) -> Value {
    let mut props = Map::new();
    for (name, kind, description) in properties {
        props.insert(
            name.to_string(),
            json!({"type": kind, "description": description}),
        );
    }
    json!({"type": "object", "properties": props, "required": required})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn streamed_pieces_join_into_whole_calls() {
        let mut calls = vec![];
        let first = json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"name":"recall","arguments":"{\"que"}}]}}]});
        let second = json!({"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"ry\":\"gpu\"}"}}]}}]});
        for event in [first, second] {
            for d in deltas(Protocol::OpenAi, &event) {
                assemble(&mut calls, d);
            }
        }
        let calls = finish(calls);
        assert_eq!(calls[0].name, "recall");
        assert_eq!(calls[0].arguments, "{\"query\":\"gpu\"}");
    }
    #[test]
    fn each_family_gets_its_own_shape() {
        let call = ToolCall {
            id: "c1".into(),
            name: "recall".into(),
            arguments: "{\"query\":\"gpu\"}".into(),
        };
        let turn = [
            json!({"role":"user","content":"hi"}),
            assistant_calls("", std::slice::from_ref(&call)),
            tool_result(&call, "found"),
        ];
        let anthropic = anthropic_messages(&turn);
        assert_eq!(anthropic[1]["content"][0]["type"], "tool_use");
        assert_eq!(anthropic[1]["content"][0]["input"]["query"], "gpu");
        assert_eq!(anthropic[2]["content"][0]["tool_use_id"], "c1");
        let (role, parts) = gemini_parts(&turn[1]).unwrap();
        assert_eq!(role, "model");
        assert_eq!(parts[0]["functionCall"]["args"]["query"], "gpu");
        let (_, parts) = gemini_parts(&turn[2]).unwrap();
        assert_eq!(parts[0]["functionResponse"]["name"], "recall");
        let mut ollama = turn[1].clone();
        ollama_message(&mut ollama);
        assert_eq!(
            ollama["tool_calls"][0]["function"]["arguments"]["query"],
            "gpu"
        );
    }
    #[test]
    fn anthropic_and_gemini_stream_calls() {
        let start = json!({"type":"content_block_start","index":1,"content_block":{"type":"tool_use","id":"t1","name":"search_web"}});
        let piece = json!({"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"{\"query\":\"x\"}"}});
        let mut calls = vec![];
        for e in [start, piece] {
            for d in deltas(Protocol::Anthropic, &e) {
                assemble(&mut calls, d);
            }
        }
        assert_eq!(finish(calls)[0].arguments, "{\"query\":\"x\"}");
        let gemini = json!({"candidates":[{"content":{"parts":[{"functionCall":{"name":"recall","args":{"query":"x"}}}]}}]});
        let calls = deltas(Protocol::Gemini, &gemini);
        assert_eq!(calls[0].arguments, "{\"query\":\"x\"}");
    }
}
