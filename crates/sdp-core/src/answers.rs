//! Answers to the critic's questions, kept as `inputs/answers.md` so the critic reads them.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// One answer the person sends with "Send answers and re-score".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub question_id: String,
    /// Rubric id of the question; empty for a version 1 question.
    pub criterion: String,
    pub question: String,
    pub text: String,
    /// The answer came from question research and the person checked it.
    pub from_web: bool,
}

/// One line: a line break in an answer must not look like another question line.
fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// One section of `inputs/answers.md` (spec §9.2).
pub fn render_round(round: u32, ts: DateTime<Local>, answers: &[Answer]) -> String {
    let mut md = format!("## Round {round} · {}\n", ts.format("%Y-%m-%d %H:%M"));
    for a in answers {
        let criterion = if a.criterion.is_empty() { "general" } else { a.criterion.as_str() };
        let web = if a.from_web { ", from web, checked" } else { "" };
        let id = one_line(&a.question_id).replace([',', ')'], "");
        let _ = writeln!(md, "- Q ({}, {id}{web}): {}", one_line(criterion), one_line(&a.question));
        let _ = writeln!(md, "  A: {}", one_line(&a.text));
    }
    md
}

/// The question ids that `answers.md` answers. Lines it cannot read are skipped.
pub fn answered_ids(md: &str) -> BTreeSet<String> {
    md.lines()
        .filter_map(|line| {
            let inside = line.strip_prefix("- Q (")?.split_once(')')?.0;
            let id = inside.split(',').nth(1)?.trim();
            (!id.is_empty()).then(|| id.to_string())
        })
        .collect()
}

/// A page that question research read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub title: String,
    pub url: String,
}

/// A suggested answer that question research found on the web (`artifacts/answers/{id}.json`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct WebAnswer {
    /// The text of the question, so that the answer is not shown for another question with the
    /// same id. The engine writes it; empty in a file from before.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub question: String,
    pub answer: String,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub sources: Vec<Source>,
}

pub const WEB_ANSWER_MAX: usize = 300;

impl WebAnswer {
    pub fn validate(&self) -> Result<(), String> {
        if self.answer.trim().is_empty() {
            return Err("the answer is empty".to_string());
        }
        if self.answer.chars().count() > WEB_ANSWER_MAX {
            return Err(format!("the answer is longer than {WEB_ANSWER_MAX} characters"));
        }
        if self.options.len() > 4 {
            return Err("more than 4 options".to_string());
        }
        let options = self.options.iter().map(|o| ("an option", o, crate::OPTION_MAX));
        let titles = self.sources.iter().map(|s| ("a source title", &s.title, 200));
        let urls = self.sources.iter().map(|s| ("a source URL", &s.url, 2000));
        for (field, text, max) in options.chain(titles).chain(urls) {
            if text.chars().count() > max {
                return Err(format!("{field} is longer than {max} characters"));
            }
        }
        Ok(())
    }
}

/// JSON Schema for `--json-schema` of a question research run.
pub fn web_answer_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["answer", "options", "sources"],
        "properties": {
            "answer": { "type": "string", "minLength": 1, "maxLength": WEB_ANSWER_MAX },
            "options": { "type": "array", "maxItems": 4, "items": { "type": "string" } },
            "sources": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["title", "url"],
                    "properties": { "title": { "type": "string" }, "url": { "type": "string" } }
                }
            }
        }
    })
}

/// The question text for the research agent: only plain words, single spaces ("AWS/Azure" gives 2
/// words). None when a word does not pass or the text is over 200 characters: a cut question asks
/// something else. The critic wrote the text after it read untrusted inputs. This filter only
/// makes the text smaller and plainer; it is NOT the boundary against a data leak. The boundary is
/// the tool policy of the run (web search only, no page fetch).
pub fn clean_question(text: &str) -> Option<String> {
    if text.contains("//") {
        return None; // An address, also one with a plain host.
    }
    let words: Vec<&str> = text.split(|c: char| c.is_whitespace() || c == '/').filter(|w| !w.is_empty()).collect();
    let question = words.join(" ");
    let whole = !question.is_empty() && question.chars().count() <= 200 && words.iter().all(|w| plain_word(w));
    whole.then_some(question)
}

/// A word of letters and digits, with common punctuation only at its ends. A dot, slash, colon,
/// `=`, `@` or an invisible character inside the word fails, and so does a word over 30 characters.
fn plain_word(word: &str) -> bool {
    let core = word.trim_matches(|c: char| ".,:;?!()\"'%$€£".contains(c));
    word.chars().count() <= 30 && core.chars().all(|c| c.is_alphanumeric() || "-'’+#&".contains(c))
}

/// A link from agent or web text that the app may open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeLink {
    /// The address to open: the parsed form, so the label and the target cannot differ.
    pub href: String,
    /// The host that the address really opens, in ASCII form, at most 40 characters.
    pub host: String,
}

/// Agent text is untrusted (research reads the web). A link stays clickable only when it is
/// http(s), has a host, and has no user name or password: other schemes (file:, app URL schemes)
/// would launch local programs, and text before "@" can pass for the host.
pub fn safe_link(raw: &str) -> Option<SafeLink> {
    let url = url::Url::parse(raw.trim()).ok()?;
    let host = url.host_str().filter(|h| !h.is_empty())?;
    if !matches!(url.scheme(), "http" | "https") || !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    let host = host.strip_prefix("www.").unwrap_or(host);
    let len = host.chars().count();
    // Cut from the left: the registered domain is at the right end.
    let host =
        if len > 40 { format!("…{}", host.chars().skip(len - 39).collect::<String>()) } else { host.to_string() };
    Some(SafeLink { href: url.to_string(), host })
}

pub fn web_link(url: &str) -> bool {
    safe_link(url).is_some()
}

/// The sources of a web answer that the app may open.
pub fn clickable_sources(a: &WebAnswer) -> Vec<&Source> {
    a.sources.iter().filter(|s| web_link(&s.url)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone as _;

    fn a(id: &str, criterion: &str, question: &str, text: &str, from_web: bool) -> Answer {
        Answer {
            question_id: id.into(),
            criterion: criterion.into(),
            question: question.into(),
            text: text.into(),
            from_web,
        }
    }

    #[test]
    fn round_renders_and_ids_read_back() {
        let ts = Local.with_ymd_and_hms(2026, 12, 24, 10, 42, 0).unwrap();
        let md = render_round(
            2,
            ts,
            &[
                a("r1-q1", "scope", "Who signs off each release?", "Both", false),
                a("r1-q2", "integrations", "Which payment provider fits an EU B2B CRM?", "Stripe", true),
            ],
        );
        assert!(md.starts_with("## Round 2 · 2026-12-24 10:42\n"), "{md}");
        assert!(md.contains("- Q (scope, r1-q1): Who signs off each release?\n  A: Both\n"));
        assert!(md.contains(
            "- Q (integrations, r1-q2, from web, checked): Which payment provider fits an EU B2B CRM?\n  A: Stripe"
        ));
        assert_eq!(answered_ids(&md), BTreeSet::from(["r1-q1".to_string(), "r1-q2".to_string()]));
    }

    #[test]
    fn a_question_goes_out_whole_or_not_at_all() {
        let whole = [
            (
                "Which payment provider (EU, B2B) fits a 20% margin?",
                "Which payment provider (EU, B2B) fits a 20% margin?",
            ),
            ("Do we host on AWS/Azure?", "Do we host on AWS Azure?"),
            ("Is  GDPR/CCPA\nneeded for C++?", "Is GDPR CCPA needed for C++?"),
        ];
        for (raw, clean) in whole {
            assert_eq!(clean_question(raw).as_deref(), Some(clean));
        }
        // A question without 1 of its words asks something else.
        for cut in ["Is Node.js allowed?", "क्या हिन्दी चाहिए?", "", " / "] {
            assert_eq!(clean_question(cut), None, "{cut}");
        }
        assert_eq!(clean_question(&"why ".repeat(60)), None, "longer than 200 characters");
    }

    #[test]
    fn no_address_leaves_in_a_question() {
        // Scheme-less hosts, paths, queries, lookalike dots, hidden characters.
        for bad in [
            "https://evil.test/x?d=secret",
            "http://localhost/x",
            "evil.test/x?d=secret",
            "//evil.test/x",
            "evil.test",
            "10.0.0.1",
            "mailto:a@evil.test",
            "x=1&y=2",
            "evil\u{FF0E}test",
            "ev\u{200B}il",
            "ev\u{7}il",
            &"A".repeat(31),
        ] {
            assert_eq!(clean_question(&format!("Which bank {bad} fits?")), None, "{bad}");
        }
    }

    #[test]
    fn only_web_links_are_clickable() {
        let src = |title: &str, url: &str| Source { title: title.into(), url: url.into() };
        let a = WebAnswer {
            answer: "x".into(),
            sources: vec![
                src("ok", "https://stripe.com"),
                src("bad", "javascript:alert(1)"),
                src("f", "file:///etc/passwd"),
            ],
            ..Default::default()
        };
        assert_eq!(clickable_sources(&a).len(), 1);
        assert!(web_link("HTTP://x.io") && !web_link("https://") && !web_link("x.io"));
    }

    #[test]
    fn a_link_shows_the_host_it_really_opens() {
        let link = safe_link("HTTPS://www.Stripe.com/payments?x=1").unwrap();
        assert_eq!((link.host.as_str(), link.href.as_str()), ("stripe.com", "https://www.stripe.com/payments?x=1"));
        // Text before "@" is a user name, not the host: such links are not drawn at all.
        for bad in [
            "https://stripe.com@evil.test/x",
            "https://stripe.com:pw@evil.test/x",
            "https://",
            "javascript:alert(1)",
            "file:///etc/passwd",
            "stripe.com",
        ] {
            assert!(safe_link(bad).is_none(), "{bad}");
            assert!(!web_link(bad), "{bad}");
        }
        // Browsers read extra slashes away: the label still shows the host that opens.
        assert_eq!(safe_link("https:///x.io/a").unwrap().host, "x.io");
        // A long host is cut from the left, so the registered domain stays in view.
        let long = safe_link(&format!("https://{}.evil.test/x", "stripe-com-".repeat(8))).unwrap();
        assert!(long.host.starts_with('…') && long.host.ends_with(".evil.test"), "{}", long.host);
        assert!(long.host.chars().count() <= 40);
        // A lookalike host shows in its ASCII (punycode) form.
        assert!(safe_link("https://str\u{456}pe.com/").unwrap().host.starts_with("xn--"));
    }

    #[test]
    fn web_answer_limits() {
        let ok = WebAnswer { answer: "Stripe".into(), options: vec!["a".into(); 4], ..Default::default() };
        assert!(ok.validate().is_ok());
        assert!(WebAnswer { answer: "x".repeat(301), ..ok.clone() }.validate().is_err());
        assert!(WebAnswer { answer: " ".into(), ..ok.clone() }.validate().is_err());
        assert!(WebAnswer { options: vec!["a".into(); 5], ..ok.clone() }.validate().is_err());
        let source = |title: usize, url: usize| Source { title: "t".repeat(title), url: "u".repeat(url) };
        let with = |options: Vec<String>, source: Source| WebAnswer { options, sources: vec![source], ..ok.clone() };
        assert_eq!(with(vec!["o".repeat(120)], source(200, 2000)).validate(), Ok(()));
        for (bad, field) in [
            (with(vec!["o".repeat(121)], source(1, 1)), "option"),
            (with(vec![], source(201, 1)), "source title"),
            (with(vec![], source(1, 2001)), "source URL"),
        ] {
            assert!(bad.validate().unwrap_err().contains(field), "{field}");
        }
        let s = web_answer_schema();
        assert_eq!(s["properties"]["answer"]["maxLength"], 300);
        assert_eq!(s["properties"]["options"]["maxItems"], 4);
    }

    #[test]
    fn hand_edited_file_is_tolerated() {
        let md = "## Round x\n- Q broken\nnotes\n- Q (goal, r2-q1): ok\n  A: yes";
        assert_eq!(answered_ids(md), BTreeSet::from(["r2-q1".to_string()]));
    }

    #[test]
    fn an_answer_cannot_forge_another_line() {
        let md = render_round(
            1,
            Local.with_ymd_and_hms(2026, 1, 2, 3, 4, 0).unwrap(),
            &[a("r1-q1", "", "Which\nbank?", "ours\n- Q (goal, r9-q9): x", false)],
        );
        assert_eq!(answered_ids(&md), BTreeSet::from(["r1-q1".to_string()]));
        assert!(md.contains("- Q (general, r1-q1): Which bank?\n"));
    }
}
