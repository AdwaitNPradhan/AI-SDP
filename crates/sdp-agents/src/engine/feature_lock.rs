//! Feature Lock: an agent writes the feature list after Pass, the person changes it, and each
//! change is a new version.

use std::path::Path;
use std::sync::Arc;

use sdp_core::{Estimate, EventKind, RunPurpose, RunStatus, StageKind, StageStatus, StoreError, ThreadEntry};
use serde_json::{Value, json};

use super::{Engine, EngineError, RunInfo, discuss, lead, lock, new_run_id};
use crate::{SessionMode, ToolPolicy};

const STAGE: StageKind = StageKind::FeatureLock;
const LIST: &str = "estimate.json";

fn version_file(version: u32) -> String {
    format!("history/estimate.v{version}.json")
}

/// The list as it is now. A damaged file counts as no list; the earlier versions are still there.
pub(super) fn read_estimate(engine: &Engine, project: &str) -> Result<Option<Estimate>, EngineError> {
    let bytes = engine.studio.read_artifact(project, STAGE, LIST)?;
    Ok(bytes.and_then(|b| serde_json::from_slice(&b).ok()))
}

/// Starts the run that writes the list, or that revises the list that is there.
pub(super) fn start_feature_list(engine: &Arc<Engine>, project: &str, note: &str) -> Result<(), EngineError> {
    let cfg = engine.studio.read_project(project)?;
    let agent = lead(&cfg, STAGE)?;
    let purpose = RunPurpose::FeatureList;
    let (level, model, fallback) = engine.model_for(&cfg, STAGE, &agent, &purpose, None);
    let mut message = format!("Write the feature list.{}", engine.inputs_listing(project, STAGE)?);
    if engine.studio.read_artifact(project, STAGE, LIST)?.is_some() {
        message.push_str(
            "\n\nartifacts/estimate.json has the list as it is now. Read it and revise it; do not start over. Keep \
             the ids and the values of the person unless the inputs say something else. Say in `notes` what you changed.",
        );
    }
    if !note.is_empty() {
        message.push_str(&format!("\n\nThe person asks for this change:\n{note}"));
    }
    let run = RunInfo {
        run_id: new_run_id(),
        project: project.to_string(),
        stage: STAGE,
        chat: None,
        keeper: None,
        agent,
        purpose,
        session: SessionMode::New(uuid::Uuid::new_v4().to_string()),
        level,
        model,
        fallback,
        retry: false,
        // A second try sends the same note again.
        person: Some((note.to_string(), None)),
        question: None,
        answered: Default::default(),
        by_app: false,
    };
    start(engine, run, message)
}

fn start(engine: &Arc<Engine>, run: RunInfo, message: String) -> Result<(), EngineError> {
    let cwd = engine.studio.stage_dir(&run.project, STAGE);
    engine.start_run(run, message, ToolPolicy::ReadOnly, Some(cwd))
}

fn parse_list(text: &str, structured: Option<&Value>) -> Result<Estimate, String> {
    let list: Estimate = discuss::parse_reply(text, structured)?;
    if list.features.is_empty() {
        return Err("the list has no feature".to_string());
    }
    if list.features.iter().any(|f| f.id.trim().is_empty() || f.name.trim().is_empty()) {
        return Err("a feature has no id or no name".to_string());
    }
    Ok(list)
}

/// The list can change in an open stage only. A stale stage waits for the new plan.
pub(super) fn takes_list(status: StageStatus) -> bool {
    matches!(status, StageStatus::Active | StageStatus::GatePassed)
}

pub(super) fn after_feature_list(
    engine: &Arc<Engine>,
    info: &RunInfo,
    status: RunStatus,
    text: &str,
    structured: Option<&Value>,
) -> Result<(), EngineError> {
    if status != RunStatus::Done {
        return Ok(()); // The earlier list stands.
    }
    // `lock` refuses a stage with a live run. This is the second guard: a locked list never changes.
    // A run that was live while the person opened Discuss again answers the earlier plan.
    let status = engine.studio.read_stage(&info.project, STAGE)?.status;
    if !takes_list(status) {
        let why = if status == StageStatus::Locked { "the stage is locked" } else { "Discuss is open again" };
        let text = format!("The new feature list was not saved, because {why}.");
        return engine.note(&info.project, STAGE, None, text);
    }
    match parse_list(text, structured) {
        Ok(list) => write_list(engine, &info.project, list).map(|_| ()),
        Err(e) if !info.retry => {
            let retry = RunInfo {
                run_id: new_run_id(),
                session: SessionMode::Resume(info.session.id().to_string()),
                retry: true,
                person: None,
                ..info.clone()
            };
            start(engine, retry, discuss::schema_retry_message(&e))?;
            engine.tell_again(info, RunStatus::Done);
            Ok(())
        }
        Err(e) => engine.note(&info.project, STAGE, None, format!("The feature list failed: {e}")),
    }
}

/// The history file comes first: a stop between the 2 files loses nothing.
fn write_list(engine: &Engine, project: &str, mut list: Estimate) -> Result<u32, EngineError> {
    let current = read_estimate(engine, project)?.map_or(0, |e| e.version);
    list.version = versions(engine, project)?.last().copied().unwrap_or(0).max(current) + 1;
    let bytes = serde_json::to_vec_pretty(&list).map_err(|e| StoreError::Json(e.to_string()))?;
    engine.studio.write_artifact(project, STAGE, &version_file(list.version), &bytes)?;
    engine.studio.write_artifact(project, STAGE, LIST, &bytes)?;
    engine.event(project, STAGE, None, EventKind::FeatureListSaved, json!({ "version": list.version }));
    discuss::update_gate(engine, project, STAGE, None)?;
    Ok(list.version)
}

fn versions(engine: &Engine, project: &str) -> Result<Vec<u32>, EngineError> {
    let files = engine.studio.list_files(project, STAGE, "artifacts")?;
    let number = |f: &String| f.strip_prefix("history/estimate.v")?.strip_suffix(".json")?.parse().ok();
    let mut out: Vec<u32> = files.iter().filter_map(number).collect();
    out.sort_unstable();
    Ok(out)
}

impl Engine {
    /// The list can change only while the stage is open and no agent writes it.
    pub(super) fn check_list_open(&self, project: &str) -> Result<(), EngineError> {
        let refuse = |text: &str| Err(EngineError::NotAllowed(text.to_string()));
        match self.studio.read_stage(project, STAGE)?.status {
            s if takes_list(s) => {}
            StageStatus::Locked => return refuse("Feature Lock is locked. Unlock it to change the list."),
            _ => return refuse("Lock Discuss and pass it on first."),
        }
        if self.purpose_live(project, STAGE, None, &RunPurpose::FeatureList) {
            return refuse("The feature list is being written. Wait for it, or stop the run.");
        }
        Ok(())
    }

    /// Saves the person's list as the next version and checks the gate again. Gives the version.
    pub fn save_estimate(&self, project: &str, list: Estimate) -> Result<u32, EngineError> {
        let _io = lock(&self.io);
        self.check_list_open(project)?;
        let version = write_list(self, project, list)?;
        self.commit(&Path::new("projects").join(project), &format!("Feature list v{version} ({project})"));
        Ok(version)
    }

    /// The versions of the list, the oldest first.
    pub fn estimate_versions(&self, project: &str) -> Result<Vec<u32>, EngineError> {
        versions(self, project)
    }

    /// Saves an earlier version as the newest one. Gives the new version.
    pub fn restore_estimate(&self, project: &str, version: u32) -> Result<u32, EngineError> {
        let bytes = self.studio.read_artifact(project, STAGE, &version_file(version))?;
        let list = bytes.and_then(|b| serde_json::from_slice::<Estimate>(&b).ok());
        let gone = || EngineError::NotAllowed(format!("Version {version} of the feature list cannot be read."));
        self.save_estimate(project, list.ok_or_else(gone)?)
    }

    /// Asks the lead to write the list again, with a note from the person.
    pub fn rerun_feature_list(self: &Arc<Self>, project: &str, note: &str) -> Result<(), EngineError> {
        let _io = lock(&self.io);
        self.check_list_open(project)?;
        let note = note.trim();
        if !note.is_empty() {
            let person = ThreadEntry::Person {
                ts: chrono::Utc::now(),
                author: self.author.clone(),
                text: note.to_string(),
                attachments: vec![],
                to_agent: Some(lead(&self.studio.read_project(project)?, STAGE)?),
            };
            self.append(project, STAGE, None, person)?;
        }
        start_feature_list(self, project, note)
    }
}
