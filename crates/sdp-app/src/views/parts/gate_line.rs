//! One line under the stage title: what the gate still needs, or that it passed.

use gpui_kit::*;
use sdp_core::GateReport;

use crate::theme::Tokens;

pub fn gate_text(report: &GateReport) -> String {
    if report.passed {
        return "Gate passed".into();
    }
    let missing: Vec<&str> = report.checks.iter().filter(|c| !c.ok).map(|c| c.label.as_str()).collect();
    format!("Needs: {}", missing.join(" · "))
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
        let check = |label: &str, ok| GateCheck { label: label.into(), ok };
        let r = GateReport { passed: false, checks: vec![check("score ≥ 80", true), check("research", false), check("summary", false)] };
        assert_eq!(gate_text(&r), "Needs: research · summary");
        assert_eq!(gate_text(&GateReport { passed: true, checks: vec![] }), "Gate passed");
    }
}
