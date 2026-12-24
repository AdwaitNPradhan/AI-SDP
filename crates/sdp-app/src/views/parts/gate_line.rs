//! One line under the stage title: what the gate still needs, or that it passed.

use gpui_kit::*;
use sdp_core::{GateCheck, GateReport};

use crate::theme::Tokens;

pub fn gate_text(report: &GateReport) -> String {
    if report.passed {
        return "Gate passed".into();
    }
    let missing: Vec<&GateCheck> = report.checks.iter().filter(|c| !c.ok).collect();
    let words: Vec<&str> =
        missing.iter().map(|c| if c.needs.is_empty() { &c.label } else { &c.needs }.as_str()).collect();
    // A check with no "needs" words is a plain statement, such as "No gate in this version".
    let prefix = if missing.iter().all(|c| c.needs.is_empty()) { "" } else { "Needs: " };
    format!("{prefix}{}", words.join(" · "))
}

pub fn gate_line(report: &GateReport, t: Tokens) -> Div {
    let color = if report.passed { t.accent } else { t.warn };
    div().text_sm().text_color(color).child(gate_text(report))
}

#[cfg(test)]
mod tests {
    use super::gate_text;
    use sdp_core::{GateCheck, GateReport};

    #[test]
    fn gate_text_lists_only_missing_checks() {
        let check = |label: &str, ok, needs: &str| GateCheck { label: label.into(), ok, needs: needs.into() };
        let checks = vec![
            check("Score", true, "score 80"),
            check("Research", false, "research 2 of 5"),
            check("Sum", false, ""),
        ];
        assert_eq!(gate_text(&GateReport { passed: false, checks }), "Needs: research 2 of 5 · Sum");
        let none = GateReport { passed: false, checks: vec![check("No gate in this version", false, "")] };
        assert_eq!(gate_text(&none), "No gate in this version");
        assert_eq!(gate_text(&GateReport { passed: true, checks: vec![] }), "Gate passed");
    }
}
