//! Rows, filters, search and "used in" for the Agents page.

use std::collections::BTreeMap;

use sdp_core::{
    AgentCatalog, AgentSource, CatalogAgent, OTHER_GROUP, ProjectConfig, StageKind, StudioConfig, group_label,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AgentFilter {
    #[default]
    All,
    InUse,
    Yours,
    Off,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsedIn {
    pub project: Option<String>,
    pub place: String,
    pub stage: StageKind,
    pub lead: bool,
}

impl UsedIn {
    pub fn text(&self) -> String {
        let lead = if self.lead { " (lead)" } else { "" };
        format!("{} · {}{lead}", self.place, self.stage.label())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentRow {
    pub id: String,
    pub name: String,
    pub description: String,
    pub source: AgentSource,
    pub off: bool,
    pub used_in: Vec<UsedIn>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupRows {
    pub group: String,
    pub label: String,
    pub total: usize,
    pub on: usize,
    pub rows: Vec<AgentRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgentCounts {
    pub total: usize,
    pub yours: usize,
    pub off: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageAgent {
    pub id: String,
    pub name: String,
    pub lead: bool,
    pub exists: bool,
    pub off: bool,
    pub fixed: bool,
}

pub struct AgentsModel<'a> {
    pub catalog: &'a AgentCatalog,
    pub studio: &'a StudioConfig,
    pub projects: &'a [ProjectConfig],
    pub fixed: &'a [(StageKind, &'a str)], // agents that the engine always uses for a stage
}

impl AgentsModel<'_> {
    pub fn counts(&self) -> AgentCounts {
        let agents = &self.catalog.agents;
        AgentCounts {
            total: agents.len(),
            yours: agents.iter().filter(|a| a.source == AgentSource::Studio).count(),
            off: agents.iter().filter(|a| self.studio.is_off(&a.def.id)).count(),
        }
    }

    /// Every place that uses the agent: the built-in uses first, then the stages of new projects, then each project
    /// by name, each in stage order.
    pub fn used_in(&self, agent_id: &str) -> Vec<UsedIn> {
        let built_in = StageKind::ALL.into_iter().filter(|stage| self.is_fixed(*stage, agent_id));
        let mut uses: Vec<UsedIn> =
            built_in.map(|stage| UsedIn { project: None, place: "Built in".to_string(), stage, lead: false }).collect();
        let mut projects: Vec<&ProjectConfig> = self.projects.iter().collect();
        projects.sort_by_key(|p| (&p.name, &p.slug));
        for project in std::iter::once(None).chain(projects.into_iter().map(Some)) {
            for stage in StageKind::ALL {
                if let Some(at) = self.stage_ids(project, stage).iter().position(|id| id == agent_id) {
                    uses.push(UsedIn {
                        project: project.map(|p| p.slug.clone()),
                        place: project.map_or("New projects", |p| p.name.as_str()).to_string(),
                        stage,
                        lead: at == 0,
                    });
                }
            }
        }
        uses
    }

    /// Groups by label with "Other" last. Rows by name. A group with no row after the filter is left out.
    pub fn groups(&self, filter: AgentFilter, query: &str) -> Vec<GroupRows> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        let mut by_group: BTreeMap<&str, Vec<&CatalogAgent>> = BTreeMap::new();
        for agent in &self.catalog.agents {
            by_group.entry(&agent.group).or_default().push(agent);
        }
        let mut groups: Vec<GroupRows> = by_group
            .into_iter()
            .filter_map(|(group, agents)| {
                let total = agents.len();
                let on = agents.iter().filter(|a| !self.studio.is_off(&a.def.id)).count();
                let mut rows: Vec<AgentRow> = agents
                    .into_iter()
                    .filter(|a| {
                        let text = format!("{}\n{}\n{}", a.def.name, a.def.id, a.def.description).to_lowercase();
                        words.iter().all(|word| text.contains(word))
                    })
                    .map(|a| AgentRow {
                        id: a.def.id.clone(),
                        name: a.def.name.clone(),
                        description: a.def.description.clone(),
                        source: a.source,
                        off: self.studio.is_off(&a.def.id),
                        used_in: self.used_in(&a.def.id),
                    })
                    .filter(|row| match filter {
                        AgentFilter::All => true,
                        AgentFilter::InUse => !row.used_in.is_empty(),
                        AgentFilter::Yours => row.source == AgentSource::Studio,
                        AgentFilter::Off => row.off,
                    })
                    .collect();
                rows.sort_by(|a, b| a.name.cmp(&b.name));
                let group = group.to_string();
                (!rows.is_empty()).then(|| GroupRows { label: group_label(&group), group, total, on, rows })
            })
            .collect();
        groups.sort_by(|a, b| (a.group == OTHER_GROUP, &a.label).cmp(&(b.group == OTHER_GROUP, &b.label)));
        groups
    }

    /// Ok when no stage uses the agent. Else the places as text, joined by ", ".
    pub fn can_turn_off(&self, agent_id: &str) -> Result<(), String> {
        let places: Vec<String> = self.used_in(agent_id).iter().map(UsedIn::text).collect();
        if places.is_empty() { Ok(()) } else { Err(places.join(", ")) }
    }

    /// The ids of a group that a group switch turns off: every agent that is on and not in use.
    pub fn group_switch_off(&self, group: &str) -> Vec<String> {
        let agents = self.catalog.agents.iter().filter(|a| a.group == group);
        let free = agents.filter(|a| !self.studio.is_off(&a.def.id) && self.used_in(&a.def.id).is_empty());
        free.map(|a| a.def.id.clone()).collect()
    }

    /// The agents of each of the 6 stages, for new projects (`None`) or for 1 project (its slug).
    pub fn stage_rows(&self, project: Option<&str>) -> Vec<(StageKind, Vec<StageAgent>)> {
        let found = project.and_then(|slug| self.projects.iter().find(|p| p.slug == slug));
        let unknown = project.is_some() && found.is_none();
        StageKind::ALL
            .into_iter()
            .map(|stage| {
                if unknown {
                    return (stage, Vec::new());
                }
                let mut rows: Vec<StageAgent> = self
                    .stage_ids(found, stage)
                    .iter()
                    .enumerate()
                    .map(|(at, id)| self.stage_agent(id, at == 0, false))
                    .collect();
                for (_, id) in self.fixed.iter().filter(|(s, _)| *s == stage) {
                    match rows.iter_mut().find(|row| row.id == *id) {
                        Some(row) => row.fixed = true,
                        None => rows.push(self.stage_agent(id, false, true)),
                    }
                }
                (stage, rows)
            })
            .collect()
    }

    fn is_fixed(&self, stage: StageKind, agent_id: &str) -> bool {
        self.fixed.iter().any(|(s, id)| *s == stage && *id == agent_id)
    }

    /// The stage list of 1 project, or of new projects (`None`). The lead is first.
    fn stage_ids(&self, project: Option<&ProjectConfig>, stage: StageKind) -> Vec<String> {
        match project {
            Some(p) => p.agents.get(stage.dir_name()).into_iter().flatten().map(|a| a.agent.clone()).collect(),
            None => self.studio.stage_agents(stage, &|id| self.catalog.contains(id)),
        }
    }

    fn stage_agent(&self, id: &str, lead: bool, fixed: bool) -> StageAgent {
        let agent = self.catalog.get(id);
        StageAgent {
            id: id.to_string(),
            name: agent.map_or(id, |a| a.def.name.as_str()).to_string(),
            lead,
            exists: agent.is_some(),
            off: self.studio.is_off(id),
            fixed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdp_core::*;
    fn catalog() -> (tempfile::TempDir, AgentCatalog) {
        let d = tempfile::tempdir().unwrap();
        let (base, studio) = (d.path().join("base"), d.path().join("agents"));
        std::fs::create_dir_all(&base).unwrap();
        std::fs::create_dir_all(&studio).unwrap();
        let file = |name: &str, desc: &str| format!("---\nname: {name}\ndescription: {desc}\n---\n\nBody.\n");
        for stage in StageKind::ALL {
            for id in default_agents(stage) {
                std::fs::write(base.join(format!("{id}.md")), file(id, "A bundled agent.")).unwrap();
            }
        }
        std::fs::write(base.join("sales-coach.md"), file("Sales Coach", "Coaches sales reps. Use for call reviews."))
            .unwrap();
        std::fs::write(base.join("sales-engineer.md"), file("Sales Engineer", "Runs demos. Use for POC plans."))
            .unwrap();
        std::fs::write(base.join("zk-steward.md"), file("ZK Steward", "Keeps notes.")).unwrap();
        std::fs::write(studio.join("my-critic.md"), file("My Critic", "Finds weak points.")).unwrap();
        (d, AgentCatalog::load(&base, &studio).unwrap())
    }

    #[test]
    fn counts_and_used_in() {
        let (_d, catalog) = catalog();
        let mut studio = StudioConfig::default();
        studio.agents.off.insert("sales-coach".into());
        let mut acme = ProjectConfig::new("Acme CRM", "Acme Ltd", Track::Fixed);
        acme.agents.get_mut("01-discuss").unwrap().push(AgentRef {
            agent: "my-critic".into(),
            backend: BackendKind::Claude,
            model: None,
        });
        let projects = [acme];
        let m = AgentsModel { catalog: &catalog, studio: &studio, projects: &projects, fixed: &[] };
        assert_eq!(m.counts(), AgentCounts { total: catalog.agents.len(), yours: 1, off: 1 });
        let lead: Vec<String> = m.used_in("specialized-master-plan-architect").iter().map(UsedIn::text).collect();
        assert_eq!(lead, ["New projects · Discuss (lead)", "Acme CRM · Discuss (lead)"]);
        assert_eq!(m.used_in("my-critic").iter().map(UsedIn::text).collect::<Vec<_>>(), ["Acme CRM · Discuss"]);
        assert!(m.used_in("zk-steward").is_empty());
        // "engineering-code-reviewer" is in 2 stages of each place.
        assert_eq!(m.used_in("engineering-code-reviewer").len(), 4);
        assert_eq!(m.can_turn_off("zk-steward"), Ok(()));
        assert_eq!(m.can_turn_off("my-critic"), Err("Acme CRM · Discuss".to_string()));
    }

    #[test]
    fn groups_filters_and_search() {
        let (_d, catalog) = catalog();
        let mut studio = StudioConfig::default();
        studio.agents.off.insert("sales-coach".into());
        let m = AgentsModel { catalog: &catalog, studio: &studio, projects: &[], fixed: &[] };
        let all = m.groups(AgentFilter::All, "");
        let labels: Vec<&str> = all.iter().map(|g| g.label.as_str()).collect();
        assert_eq!(labels.last(), Some(&"Other"));
        assert!(labels[..labels.len() - 1].is_sorted());
        let sales = all.iter().find(|g| g.group == "sales").unwrap();
        assert_eq!((sales.total, sales.on), (2, 1));
        assert_eq!(
            sales.rows.iter().map(|r| (r.name.as_str(), r.off)).collect::<Vec<_>>(),
            [("Sales Coach", true), ("Sales Engineer", false)]
        );
        let off = m.groups(AgentFilter::Off, "");
        assert_eq!(off.len(), 1);
        assert_eq!((off[0].total, off[0].rows.len()), (2, 1));
        let yours = m.groups(AgentFilter::Yours, "");
        assert_eq!(yours.iter().flat_map(|g| &g.rows).map(|r| r.id.as_str()).collect::<Vec<_>>(), ["my-critic"]);
        let in_use = m.groups(AgentFilter::InUse, "");
        assert_eq!(
            in_use.iter().flat_map(|g| &g.rows).map(|r| r.id.as_str()).collect::<Vec<_>>(),
            [
                "design-ui-finish-gate-reviewer",
                "design-ux-architect",
                "engineering-code-reviewer",
                "engineering-devops-automator",
                "engineering-rapid-prototyper",
                "engineering-senior-developer",
                "engineering-software-architect",
                "product-manager",
                "product-sprint-prioritizer",
                "product-trend-researcher",
                "testing-evidence-collector",
                "testing-reality-checker",
                "testing-test-automation-engineer",
                "agents-orchestrator",
                "project-manager-senior",
                "research-synthesist",
                "security-senior-secops",
                "specialized-master-plan-architect",
            ]
        );
        // Search: every word, any case, in name, id or description.
        let ids = |q: &str| {
            m.groups(AgentFilter::All, q).iter().flat_map(|g| g.rows.clone()).map(|r| r.id).collect::<Vec<_>>()
        };
        assert_eq!(ids("SALES demos"), ["sales-engineer"]);
        assert_eq!(ids("zk-stew"), ["zk-steward"]);
        assert_eq!(ids("weak POINTS"), ["my-critic"]);
        assert!(ids("no such agent").is_empty());
        assert_eq!(ids("  "), ids(""));
    }

    #[test]
    fn group_switch_skips_agents_in_use_and_stage_rows_show_problems() {
        let (_d, catalog) = catalog();
        let mut studio = StudioConfig::default();
        studio.stages.insert(
            "06-ship".into(),
            StageDefaults { agents: vec!["sales-engineer".into(), "gone".into()], ..Default::default() },
        );
        let mut acme = ProjectConfig::new("Acme CRM", "Acme Ltd", Track::Fixed);
        acme.agents.insert(
            "03-prototype".into(),
            vec![AgentRef { agent: "gone".into(), backend: BackendKind::Claude, model: None }],
        );
        let projects = [acme];
        let m = AgentsModel { catalog: &catalog, studio: &studio, projects: &projects, fixed: &[] };
        assert_eq!(m.group_switch_off("sales"), ["sales-coach"]); // sales-engineer is the lead of Ship for new projects
        let new = m.stage_rows(None);
        assert_eq!(new.len(), 6);
        assert_eq!(new[5].0, StageKind::Ship);
        assert_eq!(
            new[5].1,
            [StageAgent {
                id: "sales-engineer".into(),
                name: "Sales Engineer".into(),
                lead: true,
                exists: true,
                off: false,
                fixed: false
            }]
        );
        let rows = m.stage_rows(Some("acme-crm"));
        assert_eq!(
            rows[2].1,
            [StageAgent {
                id: "gone".into(),
                name: "gone".into(),
                lead: true,
                exists: false,
                off: false,
                fixed: false
            }]
        );
        assert!(m.stage_rows(Some("no-such-project")).iter().all(|(_, a)| a.is_empty()));
    }

    #[test]
    fn fixed_agents_count_as_in_use() {
        let (_d, catalog) = catalog();
        let studio = StudioConfig::default();
        let fixed = [(StageKind::Discuss, "zk-steward"), (StageKind::Discuss, "product-manager")];
        let m = AgentsModel { catalog: &catalog, studio: &studio, projects: &[], fixed: &fixed };
        assert_eq!(m.used_in("zk-steward").iter().map(UsedIn::text).collect::<Vec<_>>(), ["Built in · Discuss"]);
        assert_eq!(m.can_turn_off("zk-steward"), Err("Built in · Discuss".to_string()));
        assert!(!m.group_switch_off("other").contains(&"zk-steward".to_string()));
        let discuss = &m.stage_rows(None)[0].1;
        // "product-manager" is in the Discuss list already: its row is marked, and no second row is added.
        assert_eq!(
            discuss.iter().filter(|a| a.id == "product-manager").map(|a| (a.fixed, a.lead)).collect::<Vec<_>>(),
            [(true, false)]
        );
        assert_eq!(
            discuss.last().unwrap(),
            &StageAgent {
                id: "zk-steward".into(),
                name: "ZK Steward".into(),
                lead: false,
                exists: true,
                off: false,
                fixed: true
            }
        );
        assert_eq!(
            m.used_in("product-manager").iter().map(UsedIn::text).collect::<Vec<_>>(),
            ["Built in · Discuss", "New projects · Discuss"]
        );
    }
}
