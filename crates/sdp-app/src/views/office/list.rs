//! The rows of the list view. Pure. A row has the same text as the hover card of its person.

use sdp_core::office::{Dot, Open, Person, RoomView, Scene};
use sdp_core::{StageKind, StageStatus};

use super::card::card_text;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListRow {
    pub id: String,
    pub stage: StageKind,
    /// The emoji and the name.
    pub title: String,
    /// The state and the run facts in 1 line.
    pub detail: String,
    /// The run dots of the person, as on the hover card.
    pub dots: Vec<Dot>,
    pub open: Open,
}

impl ListRow {
    /// The name of the row for a screen reader.
    pub fn label(&self) -> String {
        format!("{}, {}, {}", self.title, self.stage.label(), self.detail)
    }
}

pub fn state_text(status: StageStatus) -> &'static str {
    match status {
        StageStatus::NotStarted => "Not started",
        StageStatus::Active => "In progress",
        StageStatus::GatePassed => "Ready to lock",
        StageStatus::Locked => "Locked",
        StageStatus::Stale => "Out of date",
    }
}

/// "01 Discuss · In progress · 72 · Needs: answers to 3 questions".
pub fn heading(room: &RoomView) -> String {
    let mut parts = vec![format!("{:02} {}", room.stage.index() + 1, room.stage.label())];
    parts.push(state_text(room.status).to_string());
    parts.extend(room.score.map(|s| s.to_string()));
    let needs = !room.needs.is_empty() && room.status != StageStatus::NotStarted;
    parts.extend(needs.then(|| format!("Needs: {}", room.needs)));
    parts.join(" · ")
}

/// One row for each person, in the order of the scene. Give it a scene with `Capacity::NO_LIMIT`.
pub fn list_rows(scene: &Scene, clock: fn(i64) -> String) -> Vec<ListRow> {
    let row = |p: &Person| {
        let text = card_text(p, clock);
        ListRow {
            id: p.id.clone(),
            stage: p.stage,
            title: text.title,
            detail: text.lines.join(" · "),
            dots: p.dots.clone(),
            open: p.open.clone(),
        }
    };
    scene.people.iter().map(row).collect()
}

#[cfg(test)]
mod tests {
    use super::super::card::utc_clock;
    use super::super::demo;
    use super::*;
    use sdp_core::office::{Capacity, map, scene};

    #[test]
    fn the_list_shows_the_same_people_as_the_map_and_has_no_cap() {
        let input = demo::input();
        let on_map = scene(&input, map::CAPACITY);
        let rows = list_rows(&scene(&input, Capacity::NO_LIMIT), utc_clock);
        for p in &on_map.people {
            let row = rows.iter().find(|r| r.id == p.id).unwrap_or_else(|| panic!("no row for {}", p.id));
            assert_eq!((&row.open, row.stage, &row.dots), (&p.open, p.stage, &p.dots));
        }
        // The map shows 4 of the 6 runs that wait. The list shows all 6.
        assert_eq!(rows.len(), on_map.people.len() + 2);
        assert!(rows.iter().any(|r| r.id == "03-prototype/run/r18"));
    }

    #[test]
    fn a_heading_has_the_facts_of_the_name_plate() {
        let texts: Vec<String> = scene(&demo::input(), Capacity::NO_LIMIT).rooms.iter().map(heading).collect();
        assert_eq!(texts[0], "01 Discuss · Ready to lock · 86");
        assert_eq!(texts[1], "02 Feature Lock · In progress · Needs: answers to 3 questions");
        assert_eq!(texts[4], "05 Build · Not started");
    }

    #[test]
    fn a_row_has_a_name_for_a_screen_reader() {
        let rows = list_rows(&scene(&demo::input(), Capacity::NO_LIMIT), utc_clock);
        let row = rows.iter().find(|r| r.id == "03-prototype/run/r12").unwrap();
        assert_eq!(
            row.label(),
            "🎨 UI Designer, Prototype, Working · Research: Billing · balanced · sonnet · started 10:43"
        );
        let row = rows.iter().find(|r| r.id == "03-prototype/run/r18").unwrap();
        assert_eq!(row.label(), "💻 Frontend Developer, Prototype, In the queue · Chat · waits since 10:44");
    }
}
