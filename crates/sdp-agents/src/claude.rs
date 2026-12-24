use std::io::Write as _;
use std::path::PathBuf;
use std::process::Stdio;

use chrono::{TimeZone as _, Utc};
use sdp_core::{Level, LimitState, LimitStatus};
use serde_json::Value;

use crate::remote::redact;
use crate::{AgentEvent, Backend, BackendError, LineParser, RunSpec, SessionMode, ToolPolicy, Usage};

/// Claude Code, run non-interactively on the person's own login.
#[derive(Debug, Clone)]
pub struct ClaudeBackend {
    pub program: PathBuf,
}

impl Default for ClaudeBackend {
    fn default() -> Self {
        Self { program: PathBuf::from("claude") }
    }
}

impl Backend for ClaudeBackend {
    fn command(&self, spec: &RunSpec) -> Result<tokio::process::Command, BackendError> {
        let session = spec.session.id();
        if uuid::Uuid::parse_str(session).is_err() {
            return Err(BackendError::InvalidSession(session.to_string()));
        }
        // The run folder sits in the studio repo, which teammates share over git.
        for dir in [spec.run_dir.parent(), Some(spec.run_dir.as_path())].into_iter().flatten() {
            if std::fs::symlink_metadata(dir).is_ok_and(|m| m.file_type().is_symlink()) {
                return Err(BackendError::UnsafePath(dir.to_path_buf()));
            }
        }
        // Each run gets a new folder: create_dir fails if anything is already there.
        if let Some(parent) = spec.run_dir.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::create_dir(&spec.run_dir)?;
        let prompt_file = spec.run_dir.join("system.md");
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&prompt_file)?
            .write_all(spec.system_prompt.as_bytes())?;

        let mut cmd = tokio::process::Command::new(&self.program);
        cmd.args(["-p", "--output-format", "stream-json", "--verbose", "--include-partial-messages"])
            .arg("--system-prompt-file")
            .arg(&prompt_file)
            // Load no settings files: project settings come from the shared studio repo, and user
            // settings can hold broad permission rules. Login still works. Hooks, MCP and skills stay off.
            // Never --bare: it turns off OAuth, and so subscription login.
            .args(["--setting-sources", "", "--settings", r#"{"disableAllHooks":true}"#])
            .args(["--strict-mcp-config", "--disable-slash-commands"]);
        // One token per flag, so a model name or an id can never be read as another flag.
        if let Some(model) = &spec.model {
            cmd.arg(format!("--model={model}"));
        }
        cmd.args(limit_args(spec));
        cmd.arg(match &spec.session {
            SessionMode::New(id) => format!("--session-id={id}"),
            SessionMode::Resume(id) | SessionMode::Fork { from: id } => format!("--resume={id}"),
        });
        if matches!(spec.session, SessionMode::Fork { .. }) {
            cmd.arg("--fork-session");
        }
        if let Some(schema) = &spec.json_schema {
            cmd.arg("--json-schema").arg(schema.to_string());
        }
        // dontAsk denies every call that is not pre-approved here. Read is approved only
        // inside cwd; Glob and Grep are left out because their paths are not limited the same way.
        let (tools, allowed) = match spec.policy {
            ToolPolicy::ReadOnly => ("Read", "Read(./**)"),
            ToolPolicy::Research => ("WebSearch,WebFetch", "WebSearch,WebFetch"),
            ToolPolicy::WebSearch => ("WebSearch", "WebSearch"),
        };
        cmd.args(["--tools", tools, "--allowedTools", allowed, "--permission-mode", "dontAsk"])
            .current_dir(&spec.cwd)
            .env_remove("CLAUDECODE")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(unix)]
        cmd.process_group(0);
        Ok(cmd)
    }

    fn new_parser(&self) -> Box<dyn LineParser> {
        Box::new(ClaudeParser::default())
    }
}

/// The flags for the effort, the dollar limit and the model that takes over, 1 token each.
pub fn limit_args(spec: &RunSpec) -> Vec<String> {
    let flags = [
        ("--effort", spec.effort.map(|e| e.as_flag().to_string())),
        ("--max-budget-usd", spec.max_usd.map(|usd| usd.to_string())),
        ("--fallback-model", spec.fallback_model.clone()),
    ];
    flags.into_iter().filter_map(|(flag, value)| Some(format!("{flag}={}", value?))).collect()
}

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
            Some("system") if v["subtype"] == "init" => {
                if let Some(model) = v["model"].as_str() {
                    let session = v["session_id"].as_str().map(str::to_string);
                    out.push(AgentEvent::Init { model: model.to_string(), session });
                }
            }
            // The usage limit refused a call and the CLI tries again: the same news as a "rejected"
            // rate_limit_event. A retry for another reason has no `usage_limit`.
            Some("system") if v["subtype"] == "api_retry" => {
                let secs = v["usage_limit"]["resets_at"].as_i64();
                if let Some(at) = secs.and_then(|s| Utc.timestamp_opt(s, 0).single()) {
                    let status = LimitState::Rejected;
                    out.push(AgentEvent::Limit(LimitStatus { status, resets_at: Some(at), used_pct: None }));
                }
            }
            Some("rate_limit_event") => {
                let info = &v["rate_limit_info"];
                if let Some(status) = info["status"].as_str() {
                    out.push(AgentEvent::Limit(limit_status(info, status)));
                }
            }
            Some("stream_event") => {
                let delta = &v["event"]["delta"];
                if v["event"]["type"] == "content_block_delta"
                    && delta["type"] == "text_delta"
                    && let Some(t) = delta["text"].as_str()
                {
                    self.saw_delta = true;
                    out.push(AgentEvent::Text(t.to_string()));
                }
            }
            Some("assistant") => {
                // The CLI writes an API failure as a message of the agent, with this field.
                let failed = !v["error"].is_null();
                for block in v["message"]["content"].as_array().into_iter().flatten() {
                    match block["type"].as_str() {
                        Some("tool_use") => out.push(AgentEvent::ToolUse {
                            name: block["name"].as_str().unwrap_or_default().to_string(),
                            input: block["input"].clone(),
                        }),
                        // Without --include-partial-messages the whole text comes only here.
                        Some("text") if !self.saw_delta => {
                            if let Some(t) = block["text"].as_str() {
                                out.push(AgentEvent::Text(if failed { redact(t) } else { t.to_string() }));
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
                let failed = v["is_error"].as_bool().unwrap_or(false);
                if v["subtype"] == "error_max_budget_usd" {
                    out.push(AgentEvent::Error("Stopped: dollar limit".to_string()));
                } else if v["subtype"] == "success" && !failed {
                    let structured = v.get("structured_output").filter(|s| !s.is_null()).cloned();
                    out.push(AgentEvent::Done { result, structured });
                } else if failed && !result.is_empty() {
                    // An API failure (a rate limit) can come as subtype "success": the result is the reason.
                    out.push(AgentEvent::Error(redact(&result).chars().take(300).collect()));
                } else {
                    let subtype = v["subtype"].as_str().filter(|s| *s != "success").unwrap_or("error");
                    out.push(AgentEvent::Error(subtype.to_string()));
                }
            }
            _ => {}
        }
        out
    }
}

/// Reads `rate_limit_info`. The field names are those of CLI 2.1, recorded with the live check
/// `records_rate_limit_event`. A status word that this code does not know reads as Ok: an unknown
/// word must never stop the work.
fn limit_status(info: &Value, status: &str) -> LimitStatus {
    let status = match status {
        "rejected" => LimitState::Rejected,
        s if s.contains("warning") => LimitState::Warning,
        _ => LimitState::Ok,
    };
    // The used share: of the 5-hour window (what the CLI sent in the live check), or else the
    // top-level field (what its types document). Up to 1 it is a part of 1; above 1, a percent.
    let used = info["unifiedWindows"]["five_hour"]["utilization"].as_f64().or_else(|| info["utilization"].as_f64());
    let used_pct = used.map(|u| (if u > 1.0 { u } else { u * 100.0 }).round().clamp(0.0, 100.0) as u8);
    let resets_at = info["resetsAt"].as_i64().and_then(|secs| Utc.timestamp_opt(secs, 0).single());
    LimitStatus { status, resets_at, used_pct }
}

/// The Claude model of each level.
pub fn claude_model(level: Level) -> &'static str {
    match level {
        Level::Fast => "haiku",
        Level::Balanced => "sonnet",
        Level::Deep => "opus",
    }
}

/// The level that an exact Claude model name stands for, when the name tells.
pub fn claude_level(model: &str) -> Option<Level> {
    let model = model.to_ascii_lowercase();
    Level::ALL.into_iter().find(|l| model.contains(claude_model(*l)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AgentEvent, LineParser};

    #[test]
    fn init_and_limit_parse() {
        use chrono::TimeZone as _;
        use sdp_core::{LimitState, LimitStatus};
        let ev = parse_all("init-limit.jsonl");
        assert!(
            matches!(&ev[0], AgentEvent::Init { model, session: Some(_) } if model == "claude-haiku-4-5"),
            "{:?}",
            ev[0]
        );
        let limit = LimitStatus {
            status: LimitState::Warning,
            resets_at: Some(chrono::Utc.timestamp_opt(1_798_761_600, 0).unwrap()),
            used_pct: Some(85),
        };
        assert_eq!(ev[1], AgentEvent::Limit(limit));
        // Words of the CLI that the parser does not know read as "no problem", never as a stop.
        let line = |status: &str| format!(r#"{{"type":"rate_limit_event","rate_limit_info":{{"status":"{status}"}}}}"#);
        let status = |s: &str| match ClaudeParser::default().parse(&line(s)).as_slice() {
            [AgentEvent::Limit(l)] => (l.status, l.resets_at, l.used_pct),
            other => panic!("{other:?}"),
        };
        assert_eq!(status("allowed"), (LimitState::Ok, None, None));
        assert_eq!(status("rejected"), (LimitState::Rejected, None, None));
        assert_eq!(status("something_new"), (LimitState::Ok, None, None));
        assert!(ClaudeParser::default().parse(r#"{"type":"rate_limit_event"}"#).is_empty());
    }

    #[test]
    fn used_share_is_read_from_both_places() {
        let used = |info: &str| {
            let line = format!(r#"{{"type":"rate_limit_event","rate_limit_info":{info}}}"#);
            match ClaudeParser::default().parse(&line).as_slice() {
                [AgentEvent::Limit(l)] => l.used_pct,
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(used(r#"{"status":"allowed","utilization":0.42}"#), Some(42));
        assert_eq!(used(r#"{"status":"allowed","utilization":1}"#), Some(100), "up to 1 it is a part of 1");
        assert_eq!(used(r#"{"status":"allowed","utilization":73}"#), Some(73), "above 1 it is a percent");
        let both = r#"{"status":"allowed","utilization":0.5,"unifiedWindows":{"five_hour":{"utilization":0.85}}}"#;
        assert_eq!(used(both), Some(85), "the share of the 5-hour window is read first");
        assert_eq!(used(r#"{"status":"allowed","utilization":"much"}"#), None);
    }

    #[test]
    fn api_retry_with_a_usage_limit_reads_as_rejected() {
        use chrono::TimeZone as _;
        use sdp_core::{LimitState, LimitStatus};
        let parse = |line: &str| ClaudeParser::default().parse(line);
        let line = r#"{"type":"system","subtype":"api_retry","error":"rate_limit","usage_limit":{"resets_at":1798761600,"rate_limit_type":"five_hour"}}"#;
        let limit = LimitStatus {
            status: LimitState::Rejected,
            resets_at: Some(chrono::Utc.timestamp_opt(1_798_761_600, 0).unwrap()),
            used_pct: None,
        };
        assert_eq!(parse(line), [AgentEvent::Limit(limit)]);
        // A retry for another reason, or a field in a form that the parser does not know, says nothing.
        for quiet in [
            r#"{"type":"system","subtype":"api_retry","error":"overloaded"}"#,
            r#"{"type":"system","subtype":"api_retry","error":"rate_limit","usage_limit":{}}"#,
            r#"{"type":"system","subtype":"api_retry","error":"rate_limit","usage_limit":"none"}"#,
            r#"{"type":"system","subtype":"api_retry","usage_limit":{"resets_at":"soon"}}"#,
            r#"{"type":"system","subtype":"api_retry","usage_limit":{"resets_at":99999999999999999}}"#,
        ] {
            assert!(parse(quiet).is_empty(), "{quiet}");
        }
    }

    /// An API failure (a rate limit) can come as subtype "success" with `is_error`.
    #[test]
    fn error_text_is_the_reason_and_never_the_word_success() {
        let error = |result: &str| {
            let line = format!(r#"{{"type":"result","subtype":"success","is_error":true,"result":"{result}"}}"#);
            match ClaudeParser::default().parse(&line).last() {
                Some(AgentEvent::Error(e)) => e.clone(),
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(error("API Error: rate limit reached"), "API Error: rate limit reached");
        assert_eq!(error(""), "error", "no reason given");
        assert_eq!(error(&"é".repeat(400)), "é".repeat(300), "a long reason is cut to 300 characters");
        let long = format!("{} https://MADE-UP@host.test/x", "a".repeat(285));
        assert_eq!(error(&long), format!("{} host.test", "a".repeat(285)), "a cut must not hide the login");
    }

    /// The CLI also writes an API failure as a message of the agent, which goes to the event log.
    #[test]
    fn the_message_of_an_api_failure_has_no_credential() {
        let text = |extra: &str| {
            let content = r#"{"content":[{"type":"text","text":"No https://me:MADE-UP@host.test/x"}]}"#;
            let line = format!(r#"{{"type":"assistant","message":{content}{extra}}}"#);
            text_of(&ClaudeParser::default().parse(&line))
        };
        assert_eq!(text(r#","error":"server_error""#), "No host.test");
        assert_eq!(text(""), "No https://me:MADE-UP@host.test/x", "an answer is not an error text");
    }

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

    /// Recorded from the real CLI (tests/live.rs): the real stream, not a hand-written one.
    #[test]
    fn live_text_fixture_parses() {
        let ev = parse_all("live-text.jsonl");
        assert_eq!(text_of(&ev).trim(), "ok");
        assert!(
            matches!(ev.last(), Some(AgentEvent::Done { result, structured: None }) if result.trim() == "ok"),
            "{ev:?}"
        );
        assert!(ev.iter().any(|e| matches!(e, AgentEvent::Usage(_))));
    }

    #[test]
    fn live_schema_fixture_parses() {
        let ev = parse_all("live-schema.jsonl");
        let Some(AgentEvent::Done { structured: Some(v), .. }) = ev.last() else {
            panic!("no structured Done: {:?}", ev.last())
        };
        let review: sdp_core::PlanReview = serde_json::from_value(v.clone()).unwrap();
        review.validate().unwrap();
        assert!(ev.iter().any(|e| matches!(e, AgentEvent::ToolUse { name, .. } if name == "StructuredOutput")));
    }

    #[test]
    fn garbage_line_ignored() {
        let mut p = ClaudeParser::default();
        assert!(p.parse("not json").is_empty());
        assert!(p.parse("").is_empty());
        assert!(p.parse(r#"{"type":"mystery"}"#).is_empty());
    }

    use crate::{Backend, BackendError, RunSpec, SessionMode, ToolPolicy};
    use std::time::Duration;

    const U1: &str = "0193f1d2-6c8e-7a00-8000-000000000001";

    fn spec(
        dir: &std::path::Path,
        policy: ToolPolicy,
        session: SessionMode,
        schema: Option<serde_json::Value>,
    ) -> RunSpec {
        RunSpec {
            run_id: "r1".into(),
            model: Some("opus".into()),
            system_prompt: "You are the critic.".into(),
            message: "--looks like a flag".into(),
            cwd: dir.to_path_buf(),
            policy,
            timeout: Duration::from_secs(60),
            json_schema: schema,
            session,
            run_dir: dir.join("runs/r1"),
            effort: None,
            max_usd: None,
            fallback_model: None,
        }
    }

    fn args(spec: &RunSpec) -> Vec<String> {
        let cmd = ClaudeBackend::default().command(spec).unwrap();
        cmd.as_std().get_args().map(|a| a.to_string_lossy().into_owned()).collect()
    }

    fn pair(a: &[String], k: &str, v: &str) -> bool {
        a.windows(2).any(|w| w[0] == k && w[1] == v)
    }

    #[test]
    fn read_only_new_session_args() {
        let d = tempfile::tempdir().unwrap();
        let a = args(&spec(d.path(), ToolPolicy::ReadOnly, SessionMode::New(U1.into()), None));
        assert_eq!(&a[..4], ["-p", "--output-format", "stream-json", "--verbose"]);
        assert!(a.contains(&format!("--session-id={U1}")));
        assert!(a.contains(&"--model=opus".to_string()));
        assert!(a.iter().any(|x| x == "--include-partial-messages"));
        assert!(!a.iter().any(|x| x == "--json-schema" || x.starts_with("--resume")));
        for banned in ["--dangerously-skip-permissions", "--bare", "--yolo", "Bash", "Write", "Edit", "WebFetch"] {
            assert!(!a.iter().any(|x| x.contains(banned)), "{banned}");
        }
        // The message goes in on stdin, never as an argument.
        assert!(!a.iter().any(|x| x.contains("looks like a flag")));
    }

    #[test]
    fn limits_become_flags() {
        let d = tempfile::tempdir().unwrap();
        let plain = spec(d.path(), ToolPolicy::ReadOnly, SessionMode::New(U1.into()), None);
        assert!(limit_args(&plain).is_empty(), "no limit, no flag");
        let limited = RunSpec {
            effort: Some(sdp_core::Effort::Xhigh),
            max_usd: Some(1.5),
            fallback_model: Some("haiku".into()),
            ..plain
        };
        let flags = ["--effort=xhigh", "--max-budget-usd=1.5", "--fallback-model=haiku"];
        assert_eq!(limit_args(&limited), flags);
        assert!(args(&limited).windows(flags.len()).any(|w| w == flags), "the CLI gets them");
    }

    #[test]
    fn a_run_that_the_dollar_limit_stops_says_so() {
        let line = |error: bool| format!(r#"{{"type":"result","subtype":"error_max_budget_usd","is_error":{error}}}"#);
        for error in [true, false] {
            let ev = ClaudeParser::default().parse(&line(error));
            assert_eq!(ev.last(), Some(&AgentEvent::Error("Stopped: dollar limit".into())));
        }
    }

    #[test]
    fn read_only_reads_only_inside_cwd() {
        let d = tempfile::tempdir().unwrap();
        let a = args(&spec(d.path(), ToolPolicy::ReadOnly, SessionMode::New(U1.into()), None));
        assert!(pair(&a, "--tools", "Read"));
        assert!(pair(&a, "--allowedTools", "Read(./**)"));
        assert!(pair(&a, "--permission-mode", "dontAsk"));
        // Glob and Grep could search outside the folder; the engine lists the input files instead.
        assert!(!a.iter().any(|x| x.contains("Glob") || x.contains("Grep")));
    }

    #[test]
    fn project_settings_hooks_and_mcp_are_off() {
        let d = tempfile::tempdir().unwrap();
        let a = args(&spec(d.path(), ToolPolicy::ReadOnly, SessionMode::New(U1.into()), None));
        assert!(pair(&a, "--setting-sources", ""));
        assert!(pair(&a, "--settings", r#"{"disableAllHooks":true}"#));
        for flag in ["--strict-mcp-config", "--disable-slash-commands"] {
            assert!(a.iter().any(|x| x == flag), "{flag}");
        }
    }

    #[test]
    fn web_search_policy_cannot_fetch_pages() {
        let d = tempfile::tempdir().unwrap();
        let a = args(&spec(d.path(), ToolPolicy::WebSearch, SessionMode::New(U1.into()), None));
        assert!(pair(&a, "--tools", "WebSearch"));
        assert!(pair(&a, "--allowedTools", "WebSearch"));
        assert!(!a.iter().any(|x| x.contains("WebFetch") || x.contains("Read")));
    }

    #[test]
    fn research_resume_with_schema_args() {
        let d = tempfile::tempdir().unwrap();
        let schema = serde_json::json!({"type": "object"});
        let a = args(&spec(d.path(), ToolPolicy::Research, SessionMode::Resume(U1.into()), Some(schema)));
        assert!(pair(&a, "--tools", "WebSearch,WebFetch"));
        assert!(pair(&a, "--allowedTools", "WebSearch,WebFetch"));
        assert!(pair(&a, "--permission-mode", "dontAsk"));
        assert!(a.contains(&format!("--resume={U1}")));
        assert!(pair(&a, "--json-schema", r#"{"type":"object"}"#));
        assert!(!a.iter().any(|x| x.contains("Read") || x.starts_with("--session-id")));
    }

    #[test]
    fn fork_args() {
        let d = tempfile::tempdir().unwrap();
        let a = args(&spec(d.path(), ToolPolicy::ReadOnly, SessionMode::Fork { from: U1.into() }, None));
        assert!(a.contains(&format!("--resume={U1}")) && a.contains(&"--fork-session".to_string()), "{a:?}");
        assert!(!a.iter().any(|x| x.starts_with("--session-id")));
        let d = tempfile::tempdir().unwrap();
        let a = args(&spec(d.path(), ToolPolicy::ReadOnly, SessionMode::Resume(U1.into()), None));
        assert!(!a.contains(&"--fork-session".to_string()));
    }

    #[test]
    fn rejects_session_ids_that_are_not_uuids() {
        let d = tempfile::tempdir().unwrap();
        for bad in ["--dangerously-skip-permissions", "u1", ""] {
            let fork = SessionMode::Fork { from: bad.into() };
            for s in [SessionMode::Resume(bad.into()), SessionMode::New(bad.into()), fork] {
                let r = ClaudeBackend::default().command(&spec(d.path(), ToolPolicy::ReadOnly, s, None));
                assert!(matches!(r, Err(BackendError::InvalidSession(_))), "{bad}");
            }
        }
    }

    #[test]
    fn system_prompt_written_and_claudecode_removed() {
        let d = tempfile::tempdir().unwrap();
        let s = spec(d.path(), ToolPolicy::ReadOnly, SessionMode::New(U1.into()), None);
        let cmd = ClaudeBackend::default().command(&s).unwrap();
        let file = d.path().join("runs/r1/system.md");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "You are the critic.");
        let a: Vec<String> = cmd.as_std().get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert!(pair(&a, "--system-prompt-file", &file.to_string_lossy()));
        assert!(cmd.as_std().get_envs().any(|(k, v)| k == "CLAUDECODE" && v.is_none()));
        assert_eq!(cmd.as_std().get_current_dir(), Some(d.path()));
        assert_eq!(cmd.as_std().get_program(), "claude");
    }

    #[test]
    fn existing_system_md_is_never_overwritten() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("runs/r1")).unwrap();
        std::fs::write(d.path().join("runs/r1/system.md"), "old").unwrap();
        let r =
            ClaudeBackend::default().command(&spec(d.path(), ToolPolicy::ReadOnly, SessionMode::New(U1.into()), None));
        assert!(r.is_err());
        assert_eq!(std::fs::read_to_string(d.path().join("runs/r1/system.md")).unwrap(), "old");
    }

    #[test]
    fn existing_run_dir_is_refused() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("runs/r1")).unwrap();
        let r =
            ClaudeBackend::default().command(&spec(d.path(), ToolPolicy::ReadOnly, SessionMode::New(U1.into()), None));
        assert!(r.is_err());
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_run_dir_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("runs")).unwrap();
        std::os::unix::fs::symlink(outside.path(), d.path().join("runs/r1")).unwrap();
        let r =
            ClaudeBackend::default().command(&spec(d.path(), ToolPolicy::ReadOnly, SessionMode::New(U1.into()), None));
        assert!(matches!(r, Err(BackendError::UnsafePath(_))));
        assert!(std::fs::read_dir(outside.path()).unwrap().next().is_none());
    }
}
