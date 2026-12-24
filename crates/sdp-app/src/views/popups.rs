//! The pop-ups of the message box: `@` for agents and `/` for commands.

use std::ops::Range;

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_core::{AgentDef, Level, ModelChoice};

use super::composer::Composer;
use crate::theme::{MONO, Tokens};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentHit {
    pub id: String,
    pub name: String,
    pub in_stage: bool,
    pub lead: bool,
}

/// What the person can type after `/`. A command runs in the app and never goes to an agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Score,
    /// None: everything that has no result.
    Research(Option<String>),
    Answers,
    Summary,
    Model(ModelChoice),
    Features(String),
    New,
    Lock,
    Pass,
    Help,
}

/// Name and description, in the order of the list.
pub const COMMANDS: [(&str, &str); 10] = [
    ("/score", "Score the plan again"),
    ("/research", "Research again: a feature name, or all that failed"),
    ("/answers", "Go to the open questions"),
    ("/summary", "Show where the project stands"),
    ("/model", "auto, fast, balanced or deep, for the next message"),
    ("/features", "Feature Lock: make the feature list again, with a note"),
    ("/new", "Start a new chat"),
    ("/lock", "Lock this stage when it is ready"),
    ("/pass", "Pass to the next stage"),
    ("/help", "Show the commands"),
];

/// None: the text is a message, not a command. `Err` says what the person can type.
pub fn parse_command(text: &str) -> Option<Result<Command, String>> {
    if !text.starts_with('/') {
        return None;
    }
    let (name, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    let rest = rest.trim();
    Some(Ok(match name {
        "/score" => Command::Score,
        "/research" => Command::Research((!matches!(rest, "" | "failed")).then(|| rest.to_string())),
        "/answers" => Command::Answers,
        "/summary" => Command::Summary,
        "/model" => match (rest, Level::ALL.into_iter().find(|l| l.as_str() == rest)) {
            (_, Some(level)) => Command::Model(ModelChoice::Level(level)),
            ("auto", _) => Command::Model(ModelChoice::Auto),
            _ => return Some(Err("Type /model auto, fast, balanced or deep.".into())),
        },
        "/features" => Command::Features(rest.to_string()),
        "/new" => Command::New,
        "/lock" => Command::Lock,
        "/pass" => Command::Pass,
        "/help" => Command::Help,
        // "/api/v1 must stay" is a sentence, not a command.
        _ if !rest.is_empty() => return None,
        _ => {
            let names = COMMANDS.map(|(name, _)| name).join(" ");
            return Some(Err(format!("There is no command {name}. Commands: {names}")));
        }
    }))
}

/// The stage agents first, with the lead on top, then the others. A match in the id or the name
/// comes before a match in the description.
pub fn filter_agents<'a>(
    query: &str,
    stage: &[String],
    lead: &str,
    all: impl Iterator<Item = &'a AgentDef>,
) -> Vec<AgentHit> {
    let query = query.to_lowercase();
    let has = |text: &str| text.to_lowercase().contains(&query);
    let mut hits: Vec<_> = all
        .filter_map(|a| {
            let named = has(&a.id) || has(&a.name);
            let place = stage.iter().position(|s| *s == a.id);
            let hit =
                AgentHit { id: a.id.clone(), name: a.name.clone(), in_stage: place.is_some(), lead: a.id == lead };
            (named || has(&a.description)).then_some(((!hit.lead, place.unwrap_or(usize::MAX), !named), hit))
        })
        .collect();
    hits.sort_by_key(|(rank, _)| *rank);
    hits.into_iter().map(|(_, hit)| hit).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    Agents,
    Commands,
}

/// The list that the word before the cursor opens, and the place of that word. Only the first word
/// of a message chooses an agent or a command.
pub fn trigger(text: &str, cursor: usize) -> Option<(Trigger, Range<usize>)> {
    let before = text.get(..cursor)?;
    let start = before.char_indices().rev().find(|(_, c)| c.is_whitespace()).map_or(0, |(i, c)| i + c.len_utf8());
    match before[start..].chars().next()? {
        '@' if before[..start].trim().is_empty() => Some((Trigger::Agents, start..cursor)),
        '/' if start == 0 => Some((Trigger::Commands, 0..cursor)),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    Agent(AgentHit),
    Command(&'static str, &'static str),
}

/// The open list and the selected row.
pub struct Popup {
    pub rows: Vec<Row>,
    pub now: usize,
    /// How many agents the library has.
    pub total: usize,
    pub scroll: ScrollHandle,
}

impl Popup {
    /// None when nothing matches: the person types on.
    pub fn new(rows: Vec<Row>, total: usize) -> Option<Popup> {
        (!rows.is_empty()).then(|| Popup { rows, now: 0, total, scroll: ScrollHandle::new() })
    }

    pub fn step(&mut self, down: bool) {
        let n = self.rows.len();
        self.now = (self.now + if down { 1 } else { n - 1 }) % n;
        self.scroll.scroll_to_item(self.line_of(self.now));
    }

    fn first_outside(&self) -> usize {
        self.rows.iter().position(|r| matches!(r, Row::Agent(a) if !a.in_stage)).unwrap_or(self.rows.len())
    }

    /// The list has a title line above the agents of the stage and above the others.
    fn line_of(&self, row: usize) -> usize {
        match self.rows[row] {
            Row::Command(..) => row,
            Row::Agent(_) => row + usize::from(self.first_outside() > 0) + usize::from(row >= self.first_outside()),
        }
    }
}

pub fn render_popup(p: &Popup, t: Tokens, cx: &mut Context<Composer>) -> impl IntoElement {
    let outside = p.first_outside();
    let title = |text: String| div().px_3().py_1().text_xs().text_color(t.mute).child(text).into_any_element();
    let mut list = v_flex().id("popup-list").max_h(px(300.)).overflow_y_scroll().track_scroll(&p.scroll);
    for (i, row) in p.rows.iter().enumerate() {
        if matches!(row, Row::Agent(_)) {
            if i == 0 && outside > 0 {
                list = list.child(title("Agents of this stage".into()));
            }
            if i == outside {
                list = list.child(title(format!("All agents ({})", p.total)));
            }
        }
        let line = h_flex()
            .id(("popup-row", i))
            .debug_selector(|| format!("popup-row-{i}"))
            .w_full()
            .flex_none()
            .gap_3()
            .px_3()
            .py_1()
            .rounded(t.radius_btn)
            .text_sm()
            .cursor_pointer()
            .hover(move |s| s.bg(t.wash))
            .when(i == p.now, |d| d.bg(t.wash))
            .on_click(cx.listener(move |this, _, window, cx| this.pick(i, window, cx)));
        list = list.child(match row {
            Row::Agent(a) => line
                .child(a.id.clone())
                .child(div().flex_1())
                .child(div().text_xs().text_color(t.mute).child(if a.lead { "lead".into() } else { a.name.clone() })),
            Row::Command(name, about) => line
                .child(div().w(px(84.)).flex_none().font_family(MONO).child(*name))
                .child(div().text_color(t.mute).child(*about)),
        });
    }
    // Above the box, over the thread.
    deferred(
        div()
            .absolute()
            .left_0()
            .bottom_full()
            .mb_2()
            .w(px(480.))
            .max_w_full()
            .p_1p5()
            .rounded(t.radius_card)
            .border_1()
            .border_color(t.line)
            .bg(t.card)
            .shadow_lg()
            .occlude()
            .child(list),
    )
}

#[cfg(test)]
mod tests {
    use super::{COMMANDS, Command, Trigger, filter_agents, parse_command, trigger};
    use sdp_core::{Level, ModelChoice};

    const LEAD: &str = "specialized-master-plan-architect";

    fn stage() -> Vec<String> {
        [LEAD, "product-trend-researcher", "research-synthesist", "product-manager"].map(String::from).into()
    }

    fn all() -> sdp_core::AgentLibrary {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.claude/agents");
        sdp_core::AgentLibrary::load(&dir).unwrap()
    }

    #[test]
    fn stage_agents_first_lead_on_top() {
        let lib = all();
        let h = filter_agents("", &stage(), LEAD, lib.iter());
        assert!(h[0].lead && h[0].id == LEAD);
        assert!(h[..4].iter().all(|a| a.in_stage) && h[4..].iter().all(|a| !a.in_stage && !a.lead));
        assert_eq!(h.len(), 225);
    }

    #[test]
    fn filter_matches_description() {
        let lib = all();
        let find = |q: &str| filter_agents(q, &stage(), "x", lib.iter());
        assert!(find("trend").iter().any(|a| a.id == "product-trend-researcher"));
        assert!(find("SQL").iter().any(|a| !a.name.contains("SQL")), "a word of the description");
        assert!(find("no such agent anywhere").is_empty());
        // A match in the name is a better match than one in the description.
        let outside: Vec<_> = find("database").into_iter().filter(|a| !a.in_stage).collect();
        assert!(outside[0].name.contains("Database"), "{outside:?}");
    }

    #[test]
    fn commands_parse() {
        let model = |c| Some(Ok(Command::Model(c)));
        assert_eq!(parse_command("/model fast"), model(ModelChoice::Level(Level::Fast)));
        assert_eq!(parse_command("/model auto"), model(ModelChoice::Auto));
        assert!(matches!(parse_command("/model opus"), Some(Err(_))));
        let features = Command::Features("merge login and signup".into());
        assert_eq!(parse_command("/features merge login and signup"), Some(Ok(features)));
        assert_eq!(parse_command("/research"), Some(Ok(Command::Research(None))));
        assert_eq!(parse_command("/research failed"), Some(Ok(Command::Research(None))));
        assert_eq!(parse_command("/research  Log in "), Some(Ok(Command::Research(Some("Log in".into())))));
        assert!(matches!(parse_command("/nope"), Some(Err(help)) if help.contains("/score")));
        assert_eq!(parse_command("/api/v1 must stay"), None, "an unknown name with more text is a message");
        assert_eq!(parse_command("hello"), None);
        for (name, _) in COMMANDS {
            let text = if name == "/model" { "/model deep" } else { name };
            assert!(matches!(parse_command(text), Some(Ok(_))), "{name}");
        }
    }

    #[test]
    fn the_word_at_the_cursor_opens_a_list() {
        use Trigger::*;
        assert_eq!(trigger("@", 1), Some((Agents, 0..1)));
        assert_eq!(trigger("@pro now", 4), Some((Agents, 0..4)));
        assert_eq!(trigger("ask @pro now", 8), None, "a name inside the text does not choose the agent");
        assert_eq!(trigger("@pro ", 5), None);
        assert_eq!(trigger("/", 1), Some((Commands, 0..1)));
        assert_eq!(trigger("/mod", 4), Some((Commands, 0..4)));
        assert_eq!(trigger("/model f", 8), None);
        assert_eq!(trigger("a /mod", 6), None, "only the first character");
        assert_eq!(trigger(" @ü", 4), Some((Agents, 1..4)), "the message is sent without the space");
    }
}
