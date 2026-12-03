use super::{adapters::{event_text, event_thought}, tools, Protocol};
use anyhow::{anyhow, Result};
use serde_json::{json, Value};
#[derive(Default, Debug)]
pub struct Event {
    pub text: String,
    /// What the model thought before answering, when the provider streams it.
    pub thought: String,
    pub done: bool,
    pub output_limit: bool,
    pub usage: Value,
    pub calls: Vec<tools::CallDelta>,
}
pub struct Decoder {
    protocol: Protocol,
    buffer: Vec<u8>,
    data: Vec<String>,
    name: String,
}
impl Decoder {
    pub fn new(protocol: Protocol) -> Self {
        Self {
            protocol,
            buffer: vec![],
            data: vec![],
            name: String::new(),
        }
    }
    pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<Event>> {
        self.buffer.extend(bytes);
        if self.buffer.len() > 2_000_000 {
            return Err(anyhow!("Provider event exceeded the size limit."));
        }
        let mut events = vec![];
        if self.protocol == Protocol::Bedrock {
            loop {
                if self.buffer.len() < 12 {
                    break;
                }
                let size = u32::from_be_bytes(self.buffer[..4].try_into().unwrap()) as usize;
                let headers = u32::from_be_bytes(self.buffer[4..8].try_into().unwrap()) as usize;
                if !(16..=2_000_000).contains(&size) || headers + 16 > size {
                    return Err(anyhow!("Invalid Bedrock event frame."));
                }
                if self.buffer.len() < size {
                    break;
                }
                let frame: Vec<u8> = self.buffer.drain(..size).collect();
                if crc32fast::hash(&frame[..8])
                    != u32::from_be_bytes(frame[8..12].try_into().unwrap())
                    || crc32fast::hash(&frame[..size - 4])
                        != u32::from_be_bytes(frame[size - 4..].try_into().unwrap())
                {
                    return Err(anyhow!("Bedrock stream checksum failed."));
                }
                let payload: Value = serde_json::from_slice(&frame[12 + headers..size - 4])?;
                let mut pos = 12;
                let mut kind = String::new();
                while pos < 12 + headers {
                    let len = frame[pos] as usize;
                    pos += 1;
                    if pos + len + 3 > 12 + headers {
                        return Err(anyhow!("Invalid event headers."));
                    }
                    let name = std::str::from_utf8(&frame[pos..pos + len])?;
                    pos += len;
                    if frame[pos] != 7 {
                        return Err(anyhow!("Unsupported event header type."));
                    }
                    pos += 1;
                    let len = u16::from_be_bytes(frame[pos..pos + 2].try_into().unwrap()) as usize;
                    pos += 2;
                    if pos + len > 12 + headers {
                        return Err(anyhow!("Invalid event header length."));
                    }
                    let value = std::str::from_utf8(&frame[pos..pos + len])?;
                    pos += len;
                    if name == ":event-type" || name == ":exception-type" {
                        kind = value.into();
                    }
                }
                let data = if kind.is_empty() {
                    payload
                } else {
                    json!({kind:payload})
                };
                if !data["modelStreamErrorException"].is_null()
                    || !data["validationException"].is_null()
                    || !data["throttlingException"].is_null()
                {
                    return Err(anyhow!("Bedrock stream was interrupted."));
                }
                let text = data["contentBlockDelta"]["delta"]["text"]
                    .as_str()
                    .unwrap_or("")
                    .to_owned();
                events.push(Event{calls:vec![],thought:String::new(),text,output_limit:data["messageStop"]["stopReason"]=="max_tokens",done:!data["messageStop"].is_null(),usage:if data["metadata"]["usage"].is_object(){json!({"prompt_tokens":data["metadata"]["usage"]["inputTokens"],"completion_tokens":data["metadata"]["usage"]["outputTokens"]})}else{Value::Null}});
            }
            return Ok(events);
        }
        while let Some(at) = self.buffer.iter().position(|b| *b == b'\n') {
            let raw: Vec<_> = self.buffer.drain(..=at).collect();
            let line = std::str::from_utf8(&raw)?.trim_end_matches(['\r', '\n']);
            if self.protocol == Protocol::Ollama {
                if !line.is_empty() {
                    events.push(self.parse(line)?);
                }
                continue;
            }
            if line.is_empty() {
                if !self.data.is_empty() {
                    let data = std::mem::take(&mut self.data).join("\n");
                    events.push(self.parse(&data)?);
                }
                self.name.clear();
            } else if let Some(name) = line.strip_prefix("event:") {
                self.name = name.trim().into();
            } else if let Some(data) = line.strip_prefix("data:") {
                self.data.push(data.trim_start().into());
            }
        }
        Ok(events)
    }
    fn parse(&self, data: &str) -> Result<Event> {
        if data.trim() == "[DONE]" {
            return Ok(Event {
                done: true,
                ..Default::default()
            });
        }
        if self.protocol == Protocol::Replicate {
            return match self.name.as_str() {
                "output" => Ok(Event {
                    text: serde_json::from_str::<String>(data).unwrap_or(data.to_owned()),
                    ..Default::default()
                }),
                "done" => Ok(Event {
                    done: true,
                    ..Default::default()
                }),
                "error" => Err(anyhow!("Replicate stream interrupted.")),
                _ => Ok(Event::default()),
            };
        }
        let v: Value = serde_json::from_str(data)?;
        if !v["error"].is_null() || v["type"] == "error" {
            let said = v["error"]["message"]
                .as_str()
                .or(v["error"].as_str())
                .or(v["message"].as_str())
                .unwrap_or_default();
            let said = crate::text::re(r"(?i)(?:sk-|gsk_|bearer )[a-z0-9_-]{8,}")
                .replace_all(&crate::text::truncate(said, 200), "[credential]")
                .into_owned();
            return Err(anyhow!(
                "Provider interrupted its response. Partial reply is saved.{}",
                if said.is_empty() {
                    String::new()
                } else {
                    format!(" ({said})")
                }
            ));
        }
        let output_limit = v["choices"][0]["finish_reason"] == "length"
            || v["delta"]["stop_reason"] == "max_tokens"
            || v["done_reason"] == "length"
            || v["finish_reason"] == "MAX_TOKENS"
            || v["candidates"][0]["finishReason"] == "MAX_TOKENS"
            || (v["type"] == "response.incomplete"
                && v["response"]["incomplete_details"]["reason"] == "max_output_tokens");
        if v["type"] == "response.incomplete" && !output_limit {
            return Err(anyhow!("Provider returned an incomplete reply."));
        }
        let mut usage = v["usage"].clone();
        if v["type"] == "message_start" {
            usage = json!({"prompt_tokens":v["message"]["usage"]["input_tokens"]});
        }
        if v["type"] == "message_delta" {
            usage = json!({"completion_tokens":v["usage"]["output_tokens"]});
        }
        if !v["usageMetadata"].is_null() {
            usage = json!({"prompt_tokens":v["usageMetadata"]["promptTokenCount"],"completion_tokens":v["usageMetadata"]["candidatesTokenCount"],"reasoning_tokens":v["usageMetadata"]["thoughtsTokenCount"]});
        }
        if !v["response"]["usage"].is_null() {
            usage = json!({"prompt_tokens":v["response"]["usage"]["input_tokens"],"completion_tokens":v["response"]["usage"]["output_tokens"]});
        }
        if self.protocol == Protocol::Ollama && v["done"] == true {
            usage =
                json!({"prompt_tokens":v["prompt_eval_count"],"completion_tokens":v["eval_count"]});
        }
        if v["type"] == "message-end" {
            usage = json!({"prompt_tokens":v["delta"]["usage"]["tokens"]["input_tokens"],"completion_tokens":v["delta"]["usage"]["tokens"]["output_tokens"]});
        }
        Ok(Event {
            calls: tools::deltas(self.protocol, &v),
            text: event_text(self.protocol, &v).unwrap_or_default(),
            thought: event_thought(self.protocol, &v).unwrap_or_default(),
            output_limit,
            done: v["type"] == "message_stop"
                || v["type"] == "response.completed"
                || v["type"] == "message-end"
                || v["done"] == true
                || v["candidates"][0]["finishReason"] == "STOP",
            usage,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bedrock_binary_headers_and_checksums() {
        let header = |name: &str, value: &str| {
            let mut b = vec![name.len() as u8];
            b.extend(name.as_bytes());
            b.push(7);
            b.extend((value.len() as u16).to_be_bytes());
            b.extend(value.as_bytes());
            b
        };
        let frame = |kind: &str, payload: Value| {
            let h = header(":event-type", kind);
            let body = payload.to_string();
            let mut b = vec![];
            b.extend(((16 + h.len() + body.len()) as u32).to_be_bytes());
            b.extend((h.len() as u32).to_be_bytes());
            b.extend(crc32fast::hash(&b).to_be_bytes());
            b.extend(h);
            b.extend(body.as_bytes());
            b.extend(crc32fast::hash(&b).to_be_bytes());
            b
        };
        let mut decoder = Decoder::new(Protocol::Bedrock);
        let bytes = frame(
            "contentBlockDelta",
            json!({"delta":{"text":"Hello"},"contentBlockIndex":0}),
        );
        let mut text = String::new();
        for part in bytes.chunks(3) {
            for event in decoder.push(part).unwrap() {
                text.push_str(&event.text);
            }
        }
        assert_eq!(text, "Hello");
        assert!(
            decoder
                .push(&frame("messageStop", json!({"stopReason":"end_turn"})))
                .unwrap()[0]
                .done
        );
        let mut bad = bytes;
        bad[15] ^= 1;
        assert!(Decoder::new(Protocol::Bedrock).push(&bad).is_err());
    }
    #[test]
    fn fragmented_unicode_openai() {
        let text = "data: {\"choices\":[{\"delta\":{\"content\":\"Hi 🙂\"}}]}\n\ndata: [DONE]\n\n";
        let mut d = Decoder::new(Protocol::OpenAi);
        let mut out = String::new();
        let mut done = false;
        for c in text.as_bytes().chunks(2) {
            for e in d.push(c).unwrap() {
                out.push_str(&e.text);
                done |= e.done;
            }
        }
        assert_eq!(out, "Hi 🙂");
        assert!(done);
    }
    #[test]
    fn provider_families() {
        for (p, data, expected) in [
            (
                Protocol::Anthropic,
                r#"{"delta":{"text":"Hello"}}"#,
                "Hello",
            ),
            (
                Protocol::Gemini,
                r#"{"candidates":[{"content":{"parts":[{"text":"hidden","thought":true},{"text":"Hello"}]}}]}"#,
                "Hello",
            ),
            (
                Protocol::Responses,
                r#"{"type":"response.output_text.delta","delta":"Hello"}"#,
                "Hello",
            ),
            (
                Protocol::Cohere,
                r#"{"delta":{"message":{"content":{"text":"Hello"}}}}"#,
                "Hello",
            ),
        ] {
            let mut d = Decoder::new(p);
            assert_eq!(
                d.push(format!("data: {data}\n\n").as_bytes()).unwrap()[0].text,
                expected
            );
        }
    }
    #[test]
    fn replicate_sse() {
        let mut d = Decoder::new(Protocol::Replicate);
        let events = d
            .push(b"event: output\ndata: Hello\n\nevent: done\ndata: {}\n\n")
            .unwrap();
        assert_eq!(events[0].text, "Hello");
        assert!(events[1].done);
    }
    #[test]
    fn truncation_is_not_success() {
        let mut d = Decoder::new(Protocol::Anthropic);
        let events = d
            .push(b"data: {\"delta\":{\"text\":\"partial\"}}\n\ndata: {\"delta\":{\"stop_reason\":\"max_tokens\"}}\n\n")
            .unwrap();
        assert_eq!(events[0].text, "partial");
        assert!(events[1].output_limit);
        assert!(!events[1].done);
    }
    #[test]
    fn thinking_streams_apart_from_the_answer() {
        let mut d = Decoder::new(Protocol::OpenAi);
        let events = d
            .push(b"data: {\"choices\":[{\"delta\":{\"reasoning\":\"91 = 7 x 13\"}}]}

data: {\"choices\":[{\"delta\":{\"content\":\"No.\"}}]}

")
            .unwrap();
        assert_eq!(events[0].thought, "91 = 7 x 13");
        assert_eq!(events[0].text, "");
        assert_eq!(events[1].text, "No.");
        let mut a = Decoder::new(Protocol::Anthropic);
        let events = a
            .push(b"data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"hm\"}}

")
            .unwrap();
        assert_eq!(events[0].thought, "hm");
    }
    #[test]
    fn hidden_reasoning_exhaustion_is_distinct_from_visible_truncation() {
        let mut decoder = Decoder::new(Protocol::OpenAi);
        let events = decoder
            .push(b"data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"hidden\"},\"finish_reason\":\"length\"}]}\n\ndata: [DONE]\n\n")
            .unwrap();
        assert!(events[0].output_limit);
        assert!(events[0].text.is_empty());
        assert!(events[1].done);
    }
}
