//! What the Home page shows, over all projects.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use sdp_core::{
    NeedItem, ProjectConfig, RunDot, RunPurpose, StageKind, StageLine, StageState, ThreadEntry, active_stage,
    activity_line, needs_you, order_needs, read_events,
};
use serde_json::json;

use super::{Engine, EngineError};

/// A run that works now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingRun {
    pub project: String,
    pub project_name: String,
    pub stage: StageKind,
    pub run_id: String,
    /// The name of the agent.
    pub agent: String,
    pub title: Option<String>,
    pub since: DateTime<Utc>,
}

/// 1 row of the project list.
#[derive(Debug, Clone, PartialEq)]
pub struct HomeProject {
    pub slug: String,
    pub name: String,
    pub client: String,
    pub score_bar: u8,
    pub stages: Vec<(StageKind, StageState)>,
    /// The stage where the project stands.
    pub current: StageLine,
    /// The live and waiting runs.
    pub runs: Vec<RunDot>,
    pub last_activity: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct HomeData {
    pub needs: Vec<NeedItem>,
    /// The oldest run first.
    pub working: Vec<WorkingRun>,
    /// Runs that wait for a place or for the usage limit.
    pub waiting: usize,
    /// When the usage limit resets, while the CLI refuses runs.
    pub waits_until: Option<DateTime<Utc>>,
    /// The setting "Runs at the same time".
    pub slots: usize,
    /// The newest activity first.
    pub projects: Vec<HomeProject>,
    /// 1 text for each project that cannot be read.
    pub problems: Vec<String>,
}

/// 1 line of "Recent".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentLine {
    pub ts: DateTime<Utc>,
    pub project: String,
    pub project_name: String,
    pub stage: StageKind,
    pub text: String,
    pub run_id: Option<String>,
}

/// What 1 project adds to Home.
struct OneProject {
    row: HomeProject,
    needs: Vec<NeedItem>,
    working: Vec<WorkingRun>,
    waiting: usize,
}

impl Engine {
    /// Reads every project: call it off the UI thread.
    pub fn home(&self) -> Result<HomeData, EngineError> {
        let mut data =
            HomeData { waits_until: self.limit_reset(), slots: self.limits().max_parallel, ..Default::default() };
        let mut read = vec![];
        for (slug, cfg) in self.studio.each_project()? {
            match cfg {
                Ok(cfg) if cfg.archived => {}
                Ok(cfg) => match self.home_project(&cfg) {
                    Ok(one) => read.push(one),
                    Err(_) => data.problems.push(unreadable(&slug)),
                },
                Err(_) => data.problems.push(unreadable(&slug)),
            }
        }
        read.sort_by(|a, b| b.row.last_activity.cmp(&a.row.last_activity).then_with(|| a.row.name.cmp(&b.row.name)));
        for one in read {
            data.needs.extend(one.needs);
            data.working.extend(one.working);
            data.waiting += one.waiting;
            data.projects.push(one.row);
        }
        order_needs(&mut data.needs);
        data.working.sort_by_key(|run| run.since);
        Ok(data)
    }

    fn home_project(&self, cfg: &ProjectConfig) -> Result<OneProject, EngineError> {
        let slug = cfg.slug.as_str();
        let flow = self.flow_data(slug)?;
        // Today's cost is not on Home, so it is not read.
        let summary = sdp_core::summary(&flow.input(), active_stage(&flow.stages), 0.0);
        let mut started = HashMap::new();
        let mut last = None;
        for stage in StageKind::ALL {
            for entry in self.chat_threads(slug, stage)?.into_iter().flat_map(|(_, entries)| entries) {
                last = last.max(Some(entry.ts()));
                if let ThreadEntry::RunStarted { ts, run_id, .. } = entry {
                    started.insert(run_id, ts);
                }
            }
        }
        // A new project has no line yet.
        let made = || std::fs::metadata(self.studio.project_dir(slug).join("project.toml")).ok()?.modified().ok();
        let working = summary
            .runs
            .iter()
            .filter(|r| r.state == RunDot::Running)
            .map(|r| WorkingRun {
                project: slug.to_string(),
                project_name: cfg.name.clone(),
                stage: r.stage,
                run_id: r.run_id.clone(),
                agent: self.agent_name(&r.agent),
                title: match &r.purpose {
                    RunPurpose::Research { feature } => Some(feature.clone()),
                    _ => None,
                },
                since: started.get(&r.run_id).copied().unwrap_or_else(Utc::now),
            })
            .collect();
        let current = summary.stages.iter().find(|s| s.stage == summary.active).expect("every stage has a line");
        let row = HomeProject {
            slug: slug.to_string(),
            name: cfg.name.clone(),
            client: cfg.client.clone(),
            score_bar: cfg.score_bar,
            stages: flow.stages.clone().into_iter().collect(),
            current: current.clone(),
            runs: summary.runs.iter().map(|r| r.state).collect(),
            last_activity: last.or_else(|| made().map(DateTime::from)),
        };
        Ok(OneProject {
            row,
            needs: needs_you(cfg, summary.active, &summary.next),
            working,
            waiting: summary.runs.iter().filter(|r| r.state == RunDot::Waiting).count(),
        })
    }

    /// The newest events of all projects, the newest first. Reads every event file: call it off the UI thread.
    pub fn recent(&self, limit: usize) -> Result<Vec<RecentLine>, EngineError> {
        let mut out = vec![];
        for (slug, cfg) in self.studio.each_project()? {
            // `home` names the projects that cannot be read.
            let Ok(cfg) = cfg else { continue };
            if cfg.archived {
                continue;
            }
            // Events that cannot be read must not hide the other projects.
            for mut event in read_events(&self.studio.project_dir(&slug)).0 {
                if let Some(agent) = event.data["agent"].as_str() {
                    event.data["agent"] = json!(self.agent_name(agent));
                }
                let Some(text) = activity_line(&event) else { continue };
                out.push(RecentLine {
                    ts: event.ts,
                    project: slug.clone(),
                    project_name: cfg.name.clone(),
                    stage: event.stage,
                    text,
                    run_id: event.run_id,
                });
            }
        }
        out.sort_by_key(|line| std::cmp::Reverse(line.ts));
        out.truncate(limit);
        Ok(out)
    }
}

fn unreadable(slug: &str) -> String {
    format!("The project {slug} could not be read. Check its files in the studio repo.")
}

#[cfg(test)]
pub(super) mod tests {
    use std::sync::Arc;

    use chrono::{Duration, Utc};
    use sdp_core::{Event, EventKind, EventLog, ProjectConfig, StageKind, Track};
    use serde_json::json;

    use crate::{Engine, EngineConfig, RunLimits};

    pub(in super::super) fn engine() -> (Arc<Engine>, tempfile::TempDir, tokio::runtime::Runtime) {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let studio = dir.path().join("studio");
        std::fs::create_dir_all(dir.path().join("agents")).unwrap();
        std::fs::create_dir_all(&studio).unwrap();
        for args in [
            &["init", "-q"][..],
            &["config", "user.name", "Test Person"],
            &["config", "user.email", "test@example.invalid"],
            &["config", "commit.gpgsign", "false"],
        ] {
            assert!(std::process::Command::new("git").arg("-C").arg(&studio).args(args).status().unwrap().success());
        }
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let cfg = EngineConfig {
            studio_root: studio,
            agents_dir: dir.path().join("agents"),
            claude_program: dir.path().join("no-such-claude"),
            limits: RunLimits::default(),
            rt: rt.handle().clone(),
        };
        (Engine::new(cfg, tx).unwrap(), dir, rt)
    }

    fn project(engine: &Engine, name: &str) -> ProjectConfig {
        let cfg = ProjectConfig::new(name, "Client", Track::Fixed);
        engine.create_project(cfg.clone()).unwrap();
        cfg
    }

    #[test]
    fn home_skips_a_broken_project_and_names_it() {
        let (engine, dir, _rt) = engine();
        project(&engine, "Acme");
        project(&engine, "Beta");
        project(&engine, "Gamma");
        std::fs::write(dir.path().join("studio/projects/beta/project.toml"), "not toml [").unwrap();
        std::fs::write(dir.path().join("studio/projects/gamma/stages/01-discuss/state.toml"), "[[").unwrap();
        let home = engine.home().unwrap();
        assert_eq!(home.projects.iter().map(|p| p.slug.as_str()).collect::<Vec<_>>(), ["acme"]);
        assert_eq!(
            home.problems,
            [
                "The project beta could not be read. Check its files in the studio repo.",
                "The project gamma could not be read. Check its files in the studio repo.",
            ]
        );
        assert!(!engine.recent(10).unwrap().is_empty(), "the other projects still have their events");
    }

    #[test]
    fn recent_is_newest_first_and_stops_at_the_limit() {
        let (engine, dir, _rt) = engine();
        project(&engine, "Acme");
        project(&engine, "Beta");
        let add = |slug: &str, hours: i64, version: u32| {
            let event = Event {
                ts: Utc::now() + Duration::hours(hours),
                project: slug.into(),
                stage: StageKind::Discuss,
                run_id: None,
                kind: EventKind::StageLocked,
                data: json!({ "version": version }),
            };
            EventLog::new(&dir.path().join("studio/projects").join(slug), "test").append(&event).unwrap();
        };
        add("acme", 1, 1);
        add("beta", 3, 3);
        add("acme", 2, 2);
        let lines = engine.recent(3).unwrap();
        assert_eq!(
            lines.iter().map(|l| (l.project_name.as_str(), l.text.as_str())).collect::<Vec<_>>(),
            [("Beta", "Locked (version 3)"), ("Acme", "Locked (version 2)"), ("Acme", "Locked (version 1)")]
        );
    }

    #[test]
    fn an_archived_project_is_not_on_home() {
        let (engine, _dir, _rt) = engine();
        project(&engine, "Acme");
        let mut old = ProjectConfig::new("Old", "Client", Track::Fixed);
        old.archived = true;
        engine.create_project(old).unwrap();
        let home = engine.home().unwrap();
        assert_eq!(home.projects.iter().map(|p| p.slug.as_str()).collect::<Vec<_>>(), ["acme"]);
        assert!(home.problems.is_empty());
        assert!(engine.recent(10).unwrap().iter().all(|l| l.project == "acme"));
    }

    /// The time of 1 read of a studio of 20 projects with 40 runs each.
    /// Run it with `--ignored --nocapture`.
    #[test]
    #[ignore = "a measurement, not a check"]
    fn home_read_time() {
        use sdp_core::{RunPurpose, RunStatus, ThreadEntry};
        let (engine, dir, _rt) = engine();
        for p in 0..20 {
            let slug = project(&engine, &format!("Project {p}")).slug;
            for r in 0..40 {
                let run = format!("run-{p}-{r}");
                let purpose = RunPurpose::Research { feature: format!("Feature {r}") };
                let started = ThreadEntry::run_started(Utc::now(), &run, "critic", purpose);
                let text = "A line of a reply.\n".repeat(100);
                let ended = ThreadEntry::run_ended(Utc::now(), &run, RunStatus::Done, &text, None);
                for entry in [started, ended] {
                    engine.studio.append_thread(&slug, StageKind::Discuss, &entry).unwrap();
                }
                let log = EventLog::new(&dir.path().join("studio/projects").join(&slug), "test");
                for kind in [EventKind::RunStarted, EventKind::AgentText, EventKind::RunDone] {
                    let data = json!({ "text": text, "purpose": "chat", "status": "done" });
                    let (project, run_id) = (slug.clone(), Some(run.clone()));
                    let event = Event { ts: Utc::now(), project, stage: StageKind::Discuss, run_id, kind, data };
                    log.append(&event).unwrap();
                }
            }
        }
        let start = std::time::Instant::now();
        let home = engine.home().unwrap();
        let first = start.elapsed();
        engine.recent(12).unwrap();
        println!("home {first:?}, home and recent {:?}, {} projects", start.elapsed(), home.projects.len());
    }
}
