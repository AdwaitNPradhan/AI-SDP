use serde_json::Value;

use crate::{AgentEvent, LineParser, Usage};

/// Reads Claude Code `--output-format stream-json` lines.
#[derive(Debug, Default)]
pub struct ClaudeParser {
    saw_delta: bool,
}

impl LineParser for ClaudeParser {
    fn parse(&mut self, line: &str) -> Vec<AgentEvent> {
        let Ok(v) = serde_json::from_str::<Value>(line) else { return Vec::new() };
        let mut out = Vec::new();
        match v["type"].as_str() {
            Some("stream_event") => {
                let delta = &v["event"]["delta"];
                if v["event"]["type"] == "content_block_delta" && delta["type"] == "text_delta" {
                    if let Some(t) = delta["text"].as_str() {
                        self.saw_delta = true;
                        out.push(AgentEvent::Text(t.to_string()));
                    }
                }
            }
            Some("assistant") => {
                for block in v["message"]["content"].as_array().into_iter().flatten() {
                    match block["type"].as_str() {
                        Some("tool_use") => out.push(AgentEvent::ToolUse {
                            name: block["name"].as_str().unwrap_or_default().to_string(),
                            input: block["input"].clone(),
                        }),
                        // Without --include-partial-messages the whole text comes only here.
                        Some("text") if !self.saw_delta => {
                            if let Some(t) = block["text"].as_str() {
                                out.push(AgentEvent::Text(t.to_string()));
                            }
                        }
                        _ => {}
                    }
                }
                self.saw_delta = false;
            }
            Some("user") => {
                for block in v["message"]["content"].as_array().into_iter().flatten() {
                    if block["type"] == "tool_result" {
                        out.push(AgentEvent::ToolResult { ok: !block["is_error"].as_bool().unwrap_or(false) });
                    }
                }
            }
            Some("result") => {
                let u = &v["usage"];
                out.push(AgentEvent::Usage(Usage {
                    input_tokens: u["input_tokens"].as_u64().unwrap_or(0),
                    output_tokens: u["output_tokens"].as_u64().unwrap_or(0),
                    cache_read_tokens: u["cache_read_input_tokens"].as_u64().unwrap_or(0),
                    cost_usd: v["total_cost_usd"].as_f64(),
                }));
                let result = v["result"].as_str().unwrap_or_default().to_string();
                let ok = v["subtype"] == "success" && !v["is_error"].as_bool().unwrap_or(false);
                if ok {
                    let structured = v.get("structured_output").filter(|s| !s.is_null()).cloned();
                    out.push(AgentEvent::Done { result, structured });
                } else if result.is_empty() {
                    out.push(AgentEvent::Error(v["subtype"].as_str().unwrap_or("error").to_string()));
                } else {
                    out.push(AgentEvent::Error(result));
                }
            }
            _ => {}
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AgentEvent, LineParser};

    fn parse_all(f: &str) -> Vec<AgentEvent> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/claude").join(f);
        let mut p = ClaudeParser::default();
        std::fs::read_to_string(path).unwrap().lines().flat_map(|l| p.parse(l)).collect()
    }

    fn text_of(ev: &[AgentEvent]) -> String {
        ev.iter().filter_map(|e| if let AgentEvent::Text(t) = e { Some(t.as_str()) } else { None }).collect()
    }

    #[test]
    fn text_deltas_not_doubled() {
        let ev = parse_all("text.jsonl");
        assert_eq!(text_of(&ev), "Hello");
        assert!(matches!(ev.last(), Some(AgentEvent::Done { result, structured: None }) if result == "Hello"));
        let usage = ev.iter().find_map(|e| if let AgentEvent::Usage(u) = e { Some(u.clone()) } else { None }).unwrap();
        assert_eq!((usage.input_tokens, usage.output_tokens, usage.cache_read_tokens), (10, 5, 2));
        assert_eq!(usage.cost_usd, Some(0.0123));
    }

    #[test]
    fn tool_use_and_result() {
        let ev = parse_all("tool.jsonl");
        let i = ev.iter().position(|e| matches!(e, AgentEvent::ToolUse { name, .. } if name == "Read")).unwrap();
        assert!(matches!(ev[i + 1], AgentEvent::ToolResult { ok: true }));
        // No deltas in this run, so the assistant's text block is the text.
        assert_eq!(text_of(&ev), "Read it.");
    }

    #[test]
    fn structured_output_passed_through() {
        let ev = parse_all("schema.jsonl");
        let Some(AgentEvent::Done { structured: Some(v), .. }) = ev.last() else { panic!("no structured Done") };
        let review: sdp_core::PlanReview = serde_json::from_value(v.clone()).unwrap();
        review.validate().unwrap();
        assert_eq!(review.total(), 86);
    }

    #[test]
    fn error_result_becomes_error() {
        let ev = parse_all("error.jsonl");
        assert!(matches!(ev.last(), Some(AgentEvent::Error(e)) if e == "error_during_execution"));
        assert!(!ev.iter().any(|e| matches!(e, AgentEvent::Done { .. })));
    }

    #[test]
    fn garbage_line_ignored() {
        let mut p = ClaudeParser::default();
        assert!(p.parse("not json").is_empty());
        assert!(p.parse("").is_empty());
        assert!(p.parse(r#"{"type":"mystery"}"#).is_empty());
    }
}
