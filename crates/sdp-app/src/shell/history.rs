//! Where the person was, for the Back button. In memory only.

use sdp_core::StageKind;

use super::pages::Page;

const MAX_STEPS: usize = 50;

/// A page. On a stage page also its project, stage and chat.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Place {
    pub page: Page,
    pub project: Option<String>,
    pub stage: Option<StageKind>,
    pub chat: Option<String>,
}

impl Place {
    /// The sections of Settings are 1 place.
    pub fn same(&self, other: &Place) -> bool {
        self == other || matches!((&self.page, &other.page), (Page::Settings(_), Page::Settings(_)))
    }
}

#[derive(Clone, Default)]
pub struct History {
    steps: Vec<Place>,
}

impl History {
    /// The person went from `from` to `to`.
    pub fn push(&mut self, from: Place, to: &Place) {
        if from.same(to) {
            return;
        }
        self.steps.push(from);
        if self.steps.len() > MAX_STEPS {
            self.steps.remove(0);
        }
    }

    /// The place that `pop` gives.
    pub fn peek(&self, exists: impl Fn(&Place) -> bool) -> Option<&Place> {
        self.steps.iter().rev().find(|p| exists(p))
    }

    /// The newest place that still exists. The gone ones are dropped.
    pub fn pop(&mut self, exists: impl Fn(&Place) -> bool) -> Option<Place> {
        std::iter::from_fn(|| self.steps.pop()).find(|p| exists(p))
    }
}

#[cfg(test)]
mod tests {
    use super::{History, Page, Place};
    use crate::shell::pages::SettingsSection;
    use sdp_core::StageKind;

    fn page(page: Page) -> Place {
        Place { page, project: None, stage: None, chat: None }
    }

    fn stage(project: &str, chat: Option<&str>) -> Place {
        let (stage, chat) = (Some(StageKind::Discuss), chat.map(str::to_string));
        Place { page: Page::Stage, project: Some(project.into()), stage, chat }
    }

    #[test]
    fn the_same_place_adds_no_step() {
        let mut h = History::default();
        h.push(page(Page::Office), &page(Page::Office));
        h.push(stage("a", None), &stage("a", None));
        let (general, look) = (SettingsSection::General, SettingsSection::Look);
        h.push(page(Page::Settings(general)), &page(Page::Settings(look)));
        assert_eq!(h.pop(|_| true), None);
        h.push(stage("a", None), &stage("a", Some("c")));
        assert_eq!(h.pop(|_| true), Some(stage("a", None)), "another chat is another place");
    }

    #[test]
    fn sixty_steps_keep_the_newest_50() {
        let mut h = History::default();
        for n in 0..60 {
            h.push(stage(&n.to_string(), None), &page(Page::Home));
        }
        let kept: Vec<_> = std::iter::from_fn(|| h.pop(|_| true)).collect();
        assert_eq!((kept.len(), &kept[0], &kept[49]), (50, &stage("59", None), &stage("10", None)));
    }

    #[test]
    fn a_gone_place_is_skipped() {
        let mut h = History::default();
        h.push(page(Page::Office), &stage("gone", None));
        h.push(stage("gone", None), &page(Page::Home));
        let exists = |p: &Place| p.project.as_deref() != Some("gone");
        assert_eq!(h.peek(exists), Some(&page(Page::Office)));
        assert_eq!(h.pop(exists), Some(page(Page::Office)));
        assert_eq!(h.pop(|_| true), None, "the gone step went too");
    }
}
