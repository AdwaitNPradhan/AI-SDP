//! Agents from 2 folders: the bundled agents and the agents of the studio.

use std::collections::BTreeMap;
use std::fs;
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use crate::agents::{parse_agent, read_agent};
use crate::{AgentDef, StoreError, slugify};

pub const MAX_AGENT_FILE_BYTES: u64 = 64 * 1024;
pub const MAX_AGENT_ID_CHARS: usize = 64;
pub const MAX_AGENT_DESCRIPTION_CHARS: usize = 200;
pub const OTHER_GROUP: &str = "other";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentSource {
    Bundled,
    Studio,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogAgent {
    pub def: AgentDef,
    pub source: AgentSource,
    pub group: String,
}

/// A studio file that the loader skipped, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogProblem {
    pub file: String,
    pub text: String,
}

/// The agents of both folders, sorted by id. The problems are sorted by file name.
#[derive(Debug, Clone, Default)]
pub struct AgentCatalog {
    pub agents: Vec<CatalogAgent>,
    pub problems: Vec<CatalogProblem>,
}

impl AgentCatalog {
    /// `base_dir`: the bundled agents (or the folder that the person chose). `studio_agents_dir`: `<studio>/agents`,
    /// may be missing.
    pub fn load(base_dir: &Path, studio_agents_dir: &Path) -> Result<AgentCatalog, StoreError> {
        let mut found = BTreeMap::new();
        for (id, path) in md_files(base_dir)? {
            if let Some(def) = parse_agent(&id, &read_agent(&path)?) {
                found.insert(id, (def, AgentSource::Bundled));
            }
        }
        let mut problems = Vec::new();
        let studio_files = if not_a_real_folder(studio_agents_dir) {
            let folder = studio_agents_dir.file_name().unwrap_or(studio_agents_dir.as_os_str());
            let text = "Skipped: agents in the studio is not a real folder.".to_string();
            problems.push(CatalogProblem { file: folder.to_string_lossy().into_owned(), text });
            Vec::new()
        } else {
            match md_files(studio_agents_dir) {
                Err(e) if e.kind() == ErrorKind::NotFound => Vec::new(),
                files => files?,
            }
        };
        // The studio files come from git. Each one passes these checks, in this order, before the app reads it.
        for (id, path) in studio_files {
            let checked = match fs::symlink_metadata(&path) {
                Ok(meta) if meta.file_type().is_symlink() => Err("Skipped: the file is a link."),
                Ok(meta) if meta.len() > MAX_AGENT_FILE_BYTES => Err("Skipped: the file is larger than 64 KB."),
                _ if !valid_agent_id(&id) => Err("Skipped: the file name is not a valid id."),
                _ if found.contains_key(&id) => Err("Same id as a bundled agent. Rename the file."),
                meta => {
                    // A folder with such a name, or a file that cannot be read, has no text. It is a problem of
                    // that file, not of the load.
                    let readable = meta.is_ok_and(|m| m.is_file());
                    let bytes = if readable { fs::read(&path).unwrap_or_default() } else { Vec::new() };
                    parse_bytes(&id, &bytes).ok_or("Skipped: the file has no front matter.")
                }
            };
            match checked {
                Ok(def) => {
                    found.insert(id, (def, AgentSource::Studio));
                }
                Err(text) => problems.push(CatalogProblem { file: format!("{id}.md"), text: text.to_string() }),
            }
        }
        problems.sort_by(|a, b| a.file.cmp(&b.file));
        let ids: Vec<&str> = found.keys().map(String::as_str).collect();
        let groups: Vec<String> = ids.iter().map(|id| group_of(id, &ids)).collect();
        let agents = found.into_values().zip(groups).map(|((def, source), group)| CatalogAgent { def, source, group });
        Ok(AgentCatalog { agents: agents.collect(), problems })
    }

    pub fn get(&self, id: &str) -> Option<&CatalogAgent> {
        self.agents.iter().find(|a| a.def.id == id)
    }

    pub fn contains(&self, id: &str) -> bool {
        self.get(id).is_some()
    }
}

/// The `*.md` files of a folder as (file stem, path): the rule of `AgentLibrary::load`.
fn md_files(dir: &Path) -> std::io::Result<Vec<(String, PathBuf)>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "md")
            && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
        {
            files.push((stem.to_string(), path));
        }
    }
    Ok(files)
}

/// A file is an agent when it is UTF-8 text with front matter.
fn parse_bytes(id: &str, bytes: &[u8]) -> Option<AgentDef> {
    parse_agent(id, std::str::from_utf8(bytes).ok()?)
}

/// True when the place of the folder holds a link or a file. Both can come from git, and a link leads outside the
/// studio.
fn not_a_real_folder(dir: &Path) -> bool {
    // `components` drops a `/` at the end. With it, the system follows a link.
    fs::symlink_metadata(dir.components().as_path()).is_ok_and(|m| !m.is_dir())
}

/// The part of the id before the first dash, when 2 or more ids share it. Else "other".
pub fn group_of(id: &str, all_ids: &[&str]) -> String {
    fn first_part(id: &str) -> &str {
        id.split_once('-').map_or(id, |(first, _)| first)
    }
    let group = first_part(id);
    let shared = all_ids.iter().filter(|other| first_part(other) == group).count() >= 2;
    if shared { group } else { OTHER_GROUP }.to_string()
}

/// "engineering" -> "Engineering", "other" -> "Other".
pub fn group_label(group: &str) -> String {
    let mut chars = group.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// Lowercase letters, digits and single dashes; 1 to 64 characters; starts and ends with a letter or a digit.
pub fn valid_agent_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= MAX_AGENT_ID_CHARS && slugify(id) == id
}

pub struct NewAgent<'a> {
    pub name: &'a str,
    pub description: &'a str,
    pub prompt: &'a str,
}

#[derive(Debug, thiserror::Error)]
pub enum AgentFileError {
    #[error("Give the agent a name.")]
    EmptyName,
    #[error("The name must have a letter or a digit.")]
    NoId,
    #[error("Use a shorter name. The name gives an id of more than 64 characters.")]
    IdTooLong,
    #[error("An agent with the id `{0}` already exists. Use another name.")]
    IdTaken(String),
    #[error("The description must be 1 line of at most 200 characters.")]
    BadDescription,
    #[error("The name and the description cannot contain \" or \\.")]
    BadCharacter,
    #[error("Write the prompt of the agent.")]
    EmptyPrompt,
    #[error("The file is larger than 64 KB.")]
    TooLarge,
    #[error("The file must start with front matter: a `---` line, `name:` and `description:` lines, and a `---` line.")]
    NoFrontMatter,
    #[error("The file name must be an id: lowercase letters, digits and dashes, and end in .md.")]
    BadFileName,
    #[error("Only your own agents can be changed.")]
    NotYours,
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// Writes `<studio_agents_dir>/<id>.md`. Returns the id. `taken` says whether an id is already in the catalog.
pub fn write_agent(
    studio_agents_dir: &Path,
    agent: &NewAgent,
    taken: &dyn Fn(&str) -> bool,
) -> Result<String, AgentFileError> {
    let text = file_text("", agent)?;
    let id = slugify(agent.name);
    if id.is_empty() {
        return Err(AgentFileError::NoId);
    }
    if id.len() > MAX_AGENT_ID_CHARS {
        return Err(AgentFileError::IdTooLong);
    }
    save(&free_path(studio_agents_dir, &id, taken)?, text.as_bytes())?;
    Ok(id)
}

/// Replaces the text of an agent that the person owns. The id stays.
pub fn update_agent(studio_agents_dir: &Path, id: &str, agent: &NewAgent) -> Result<(), AgentFileError> {
    let path = own_path(studio_agents_dir, id)?;
    // The loader skips a larger file, so the person cannot change it as an agent.
    if fs::symlink_metadata(&path)?.len() > MAX_AGENT_FILE_BYTES {
        return Err(AgentFileError::TooLarge);
    }
    let old = fs::read(&path)?;
    let text = std::str::from_utf8(&old).ok();
    let front =
        text.and_then(|t| t.strip_prefix("---\n")).and_then(|rest| rest.find("\n---\n").map(|end| &rest[..end]));
    save(&path, file_text(front.ok_or(AgentFileError::NoFrontMatter)?, agent)?.as_bytes())
}

/// Copies a `.md` file into the folder after the same checks. Returns the id.
pub fn import_agent(
    studio_agents_dir: &Path,
    file: &Path,
    taken: &dyn Fn(&str) -> bool,
) -> Result<String, AgentFileError> {
    let meta = fs::symlink_metadata(file)?;
    // `is_file` is false for a link. Its target can be any file of this Mac.
    if !meta.is_file() || file.extension().is_none_or(|e| e != "md") {
        return Err(AgentFileError::BadFileName);
    }
    if meta.len() > MAX_AGENT_FILE_BYTES {
        return Err(AgentFileError::TooLarge);
    }
    let id = file.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    let path = free_path(studio_agents_dir, id, taken)?;
    let bytes = fs::read(file)?;
    if parse_bytes(id, &bytes).is_none() {
        return Err(AgentFileError::NoFrontMatter);
    }
    save(&path, &bytes)?;
    Ok(id.to_string())
}

pub fn delete_agent(studio_agents_dir: &Path, id: &str) -> Result<(), AgentFileError> {
    Ok(fs::remove_file(own_path(studio_agents_dir, id)?)?)
}

/// `<dir>/<id>.md`. A bad id is refused, and this stops a path such as `../x`. A link or a file at the place of the
/// folder is refused too.
fn agent_path(dir: &Path, id: &str) -> Result<PathBuf, AgentFileError> {
    if !valid_agent_id(id) {
        return Err(AgentFileError::BadFileName);
    }
    if not_a_real_folder(dir) {
        return Err(std::io::Error::other("agents in the studio is not a real folder. Make it a folder.").into());
    }
    Ok(dir.join(format!("{id}.md")))
}

/// The file of an agent that the person owns: a real file in the studio folder, not a link.
fn own_path(dir: &Path, id: &str) -> Result<PathBuf, AgentFileError> {
    let path = agent_path(dir, id)?;
    if fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()) { Ok(path) } else { Err(AgentFileError::NotYours) }
}

/// The path for a new agent. The id must be free in the catalog and in the folder.
fn free_path(dir: &Path, id: &str, taken: &dyn Fn(&str) -> bool) -> Result<PathBuf, AgentFileError> {
    let path = agent_path(dir, id)?;
    // `symlink_metadata` also sees a link that has no target. `exists` does not.
    // shortcut: no lock between this check and the write, so the last of 2 writers of 1 id at the same moment wins;
    // use an exclusive rename if 2 writers can run at the same time.
    if taken(id) || fs::symlink_metadata(&path).is_ok() {
        return Err(AgentFileError::IdTaken(id.to_string()));
    }
    Ok(path)
}

/// The text of an agent file. `front` holds the front-matter lines of the old file. The first `name:` line and the
/// first `description:` line change in their places, a missing one goes at the end, and every other line stays.
fn file_text(front: &str, agent: &NewAgent) -> Result<String, AgentFileError> {
    let (name, description, prompt) = (agent.name.trim(), agent.description.trim(), agent.prompt.trim());
    let breaks = |s: &str| s.contains(['\n', '\r']);
    if name.is_empty() {
        return Err(AgentFileError::EmptyName);
    }
    if description.is_empty() || breaks(description) || description.chars().count() > MAX_AGENT_DESCRIPTION_CHARS {
        return Err(AgentFileError::BadDescription);
    }
    // Each value goes between quotes on 1 line, and the reader does not unescape it.
    if breaks(name) || [name, description].iter().any(|s| s.contains(['"', '\\'])) {
        return Err(AgentFileError::BadCharacter);
    }
    if prompt.is_empty() {
        return Err(AgentFileError::EmptyPrompt);
    }
    let mut new = [Some(format!("name: \"{name}\"")), Some(format!("description: \"{description}\""))];
    let mut lines: Vec<String> = front
        .lines()
        .map(|line| {
            let key = ["name:", "description:"].iter().position(|key| line.starts_with(key));
            key.and_then(|i| new[i].take()).unwrap_or_else(|| line.to_string())
        })
        .collect();
    lines.extend(new.into_iter().flatten());
    Ok(format!("---\n{}\n---\n\n{prompt}\n", lines.join("\n")))
}

/// Writes a temp file and renames it. A crash or a full disk never leaves half a file, and a link at `path` is
/// replaced, not followed. It does not call `store::write_atomic`, which leaves its temp file after a failed write.
fn save(path: &Path, bytes: &[u8]) -> Result<(), AgentFileError> {
    // The loader skips a larger file, so the app never writes one.
    if bytes.len() as u64 > MAX_AGENT_FILE_BYTES {
        return Err(AgentFileError::TooLarge);
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let tmp = path.with_extension(format!("tmp-{}-{nanos}", std::process::id()));
    let written = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_data()
        })
        .and_then(|()| fs::rename(&tmp, path));
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    Ok(written?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent_file(name: &str) -> String {
        format!("---\nname: {name}\ndescription: Does a thing. Use for tests.\n---\n\nBody of {name}.\n")
    }
    fn dirs() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let (base, studio) = (d.path().join("base"), d.path().join("studio-agents"));
        std::fs::create_dir_all(&base).unwrap();
        for id in ["engineering-code-reviewer", "engineering-software-architect", "product-manager", "zk-steward"] {
            std::fs::write(base.join(format!("{id}.md")), agent_file(id)).unwrap();
        }
        (d, base, studio)
    }

    #[test]
    fn two_layers_load_with_groups() {
        let (_d, base, studio) = dirs();
        // A missing studio folder is fine.
        let c = AgentCatalog::load(&base, &studio).unwrap();
        assert_eq!(c.agents.len(), 4);
        std::fs::create_dir_all(&studio).unwrap();
        std::fs::write(studio.join("my-critic.md"), agent_file("My Critic")).unwrap();
        std::fs::write(studio.join("notes.txt"), "not an agent").unwrap();
        let c = AgentCatalog::load(&base, &studio).unwrap();
        let ids: Vec<&str> = c.agents.iter().map(|a| a.def.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "engineering-code-reviewer",
                "engineering-software-architect",
                "my-critic",
                "product-manager",
                "zk-steward"
            ]
        );
        assert_eq!(c.get("my-critic").unwrap().source, AgentSource::Studio);
        assert_eq!(c.get("my-critic").unwrap().def.name, "My Critic");
        assert_eq!(c.get("engineering-code-reviewer").unwrap().group, "engineering");
        assert_eq!(c.get("product-manager").unwrap().group, "other"); // only 1 agent starts with "product"
        assert_eq!(c.get("zk-steward").unwrap().group, "other");
        assert!(c.problems.is_empty() && c.contains("zk-steward") && !c.contains("nobody"));
        assert_eq!(
            (group_label("engineering"), group_label("other")),
            ("Engineering".to_string(), "Other".to_string())
        );
    }

    #[cfg(unix)]
    #[test]
    fn link_big_file_and_clash_are_skipped() {
        let (d, base, studio) = dirs();
        std::fs::create_dir_all(&studio).unwrap();
        let secret = d.path().join("secret.md");
        std::fs::write(&secret, agent_file("Secret")).unwrap();
        std::os::unix::fs::symlink(&secret, studio.join("linked.md")).unwrap();
        std::fs::write(studio.join("big.md"), format!("{}{}", agent_file("Big"), "x".repeat(70_000))).unwrap();
        std::fs::write(studio.join("product-manager.md"), agent_file("Fake Manager")).unwrap();
        std::fs::write(studio.join("Bad Name.md"), agent_file("Bad")).unwrap();
        std::fs::write(studio.join("no-front.md"), "just text").unwrap();
        let c = AgentCatalog::load(&base, &studio).unwrap();
        assert_eq!(c.agents.len(), 4);
        assert_eq!(c.get("product-manager").unwrap().source, AgentSource::Bundled);
        assert_eq!(c.get("product-manager").unwrap().def.name, "product-manager");
        let p: Vec<(&str, &str)> = c.problems.iter().map(|p| (p.file.as_str(), p.text.as_str())).collect();
        assert_eq!(
            p,
            [
                ("Bad Name.md", "Skipped: the file name is not a valid id."),
                ("big.md", "Skipped: the file is larger than 64 KB."),
                ("linked.md", "Skipped: the file is a link."),
                ("no-front.md", "Skipped: the file has no front matter."),
                ("product-manager.md", "Same id as a bundled agent. Rename the file."),
            ]
        );
    }

    #[test]
    fn ids() {
        for ok in ["a", "my-critic", "agent-2", "x1"] {
            assert!(valid_agent_id(ok), "{ok}");
        }
        let long = "a".repeat(65);
        for bad in ["", "-a", "a-", "a--b", "My-Agent", "a_b", "a b", "../x", "a/b", "é", long.as_str()] {
            assert!(!valid_agent_id(bad), "{bad}");
        }
        assert!(valid_agent_id(&"a".repeat(64)));
        let all = ["design-ui", "design-ux", "solo-agent", "plain"];
        assert_eq!(all.map(|id| group_of(id, &all)), ["design", "design", "other", "other"]);
    }

    #[test]
    fn write_update_import_and_delete_an_own_agent() {
        let (d, base, studio) = dirs();
        let taken = |id: &str| id == "product-manager";
        let new = NewAgent {
            name: " My Critic: v2 ",
            description: "Finds weak points. Use for plan reviews.",
            prompt: "You are a critic.\n",
        };
        let id = write_agent(&studio, &new, &taken).unwrap();
        assert_eq!(id, "my-critic-v2");
        assert_eq!(
            std::fs::read_to_string(studio.join("my-critic-v2.md")).unwrap(),
            "---\nname: \"My Critic: v2\"\ndescription: \"Finds weak points. Use for plan reviews.\"\n---\n\nYou are a critic.\n"
        );
        let c = AgentCatalog::load(&base, &studio).unwrap();
        let a = c.get("my-critic-v2").unwrap();
        assert_eq!(
            (a.def.name.as_str(), a.def.description.as_str(), a.def.body.as_str()),
            ("My Critic: v2", "Finds weak points. Use for plan reviews.", "You are a critic.\n")
        );
        // Refusals.
        let bad = |n: &'static str, desc: &'static str, p: &'static str| {
            write_agent(&studio, &NewAgent { name: n, description: desc, prompt: p }, &taken).unwrap_err()
        };
        assert!(matches!(bad("  ", "d", "p"), AgentFileError::EmptyName));
        assert!(matches!(bad("!!!", "d", "p"), AgentFileError::NoId));
        assert!(matches!(bad("Product Manager", "d", "p"), AgentFileError::IdTaken(id) if id == "product-manager"));
        assert!(matches!(bad("My Critic v2", "d", "p"), AgentFileError::IdTaken(_))); // the file exists
        assert!(matches!(bad("A", "two\nlines", "p"), AgentFileError::BadDescription));
        assert!(matches!(bad("A", Box::leak("d".repeat(201).into_boxed_str()), "p"), AgentFileError::BadDescription));
        assert!(matches!(bad("Say \"hi\"", "d", "p"), AgentFileError::BadCharacter));
        assert!(matches!(bad("A", "d", " \n"), AgentFileError::EmptyPrompt));
        assert!(matches!(bad(Box::leak("a".repeat(65).into_boxed_str()), "d", "p"), AgentFileError::IdTooLong));
        // Update keeps the id.
        update_agent(
            &studio,
            "my-critic-v2",
            &NewAgent { name: "Critic", description: "New text.", prompt: "Changed." },
        )
        .unwrap();
        assert!(std::fs::read_to_string(studio.join("my-critic-v2.md")).unwrap().contains("name: \"Critic\""));
        // Other front-matter lines stay.
        std::fs::write(
            studio.join("with-extras.md"),
            "---\nname: Old\ncolor: blue\ndescription: Old text.\ntools: Read, Grep\n---\n\nOld body.\n",
        )
        .unwrap();
        update_agent(&studio, "with-extras", &NewAgent { name: "New", description: "New text.", prompt: "New body." })
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(studio.join("with-extras.md")).unwrap(),
            "---\nname: \"New\"\ncolor: blue\ndescription: \"New text.\"\ntools: Read, Grep\n---\n\nNew body.\n"
        );
        assert!(matches!(update_agent(&studio, "product-manager", &new).unwrap_err(), AgentFileError::NotYours));
        assert!(matches!(update_agent(&studio, "../base/zk-steward", &new).unwrap_err(), AgentFileError::BadFileName));
        // Import.
        let src = d.path().join("imported-agent.md");
        std::fs::write(&src, agent_file("Imported")).unwrap();
        assert_eq!(import_agent(&studio, &src, &taken).unwrap(), "imported-agent");
        assert!(matches!(import_agent(&studio, &src, &taken).unwrap_err(), AgentFileError::IdTaken(_)));
        let plain = d.path().join("plain.md");
        std::fs::write(&plain, "no front matter").unwrap();
        assert!(matches!(import_agent(&studio, &plain, &taken).unwrap_err(), AgentFileError::NoFrontMatter));
        let upper = d.path().join("Upper.md");
        std::fs::write(&upper, agent_file("U")).unwrap();
        assert!(matches!(import_agent(&studio, &upper, &taken).unwrap_err(), AgentFileError::BadFileName));
        let big = d.path().join("big-one.md");
        std::fs::write(&big, format!("{}{}", agent_file("Big"), "x".repeat(70_000))).unwrap();
        assert!(matches!(import_agent(&studio, &big, &taken).unwrap_err(), AgentFileError::TooLarge));
        // Delete.
        delete_agent(&studio, "imported-agent").unwrap();
        assert!(!studio.join("imported-agent.md").exists());
        assert!(matches!(delete_agent(&studio, "imported-agent").unwrap_err(), AgentFileError::NotYours));
        assert!(matches!(delete_agent(&studio, "../base/zk-steward").unwrap_err(), AgentFileError::BadFileName));
        assert!(base.join("zk-steward.md").exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_never_leads_outside_the_studio() {
        let (d, base, studio) = dirs();
        let new = NewAgent { name: "Mine", description: "d", prompt: "p" };
        let outside = d.path().join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("private.md"), agent_file("Private")).unwrap();
        // The place of the folder holds a link, then a plain file. The bundled agents still load, and nothing behind
        // the link is read, written or deleted.
        let not_a_folder = |dir: &Path| {
            let c = AgentCatalog::load(&base, dir).unwrap();
            assert_eq!(c.agents.len(), 4);
            let text = "Skipped: agents in the studio is not a real folder.".to_string();
            assert_eq!(c.problems, [CatalogProblem { file: "studio-agents".to_string(), text }]);
            let refused = [
                write_agent(dir, &new, &|_| false).map(drop),
                import_agent(dir, &outside.join("private.md"), &|_| false).map(drop),
                update_agent(dir, "private", &new),
                delete_agent(dir, "private"),
            ];
            for refusal in refused {
                let text = refusal.unwrap_err().to_string();
                assert_eq!(text, "agents in the studio is not a real folder. Make it a folder.");
            }
        };
        std::os::unix::fs::symlink(&outside, &studio).unwrap();
        not_a_folder(&studio);
        not_a_folder(&d.path().join("studio-agents/")); // a `/` at the end changes nothing
        std::fs::remove_file(&studio).unwrap();
        std::fs::write(&studio, "a file, not a folder").unwrap();
        not_a_folder(&studio);
        // A file is a link: no update through it, no new agent in its place, and no import of it.
        std::fs::remove_file(&studio).unwrap();
        std::fs::create_dir_all(&studio).unwrap();
        std::os::unix::fs::symlink(outside.join("private.md"), studio.join("linked.md")).unwrap();
        std::os::unix::fs::symlink(outside.join("missing.md"), studio.join("mine.md")).unwrap();
        assert!(matches!(update_agent(&studio, "linked", &new).unwrap_err(), AgentFileError::NotYours));
        assert!(matches!(write_agent(&studio, &new, &|_| false).unwrap_err(), AgentFileError::IdTaken(_)));
        let link = studio.join("linked.md");
        assert!(matches!(import_agent(&studio, &link, &|_| false).unwrap_err(), AgentFileError::BadFileName));
        assert_eq!(std::fs::read_to_string(outside.join("private.md")).unwrap(), agent_file("Private"));
        assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn a_studio_file_reports_its_first_failed_check() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let (_d, base, studio) = dirs();
        std::fs::create_dir_all(&studio).unwrap();
        // Each file fails 2 checks or more. The problem names the check that comes first.
        symlink(base.join("zk-steward.md"), studio.join("zk-steward.md")).unwrap(); // a link, a clash
        symlink(base.join("zk-steward.md"), studio.join("Bad Link.md")).unwrap(); // a link, a bad id
        std::fs::write(studio.join("Big Name.md"), "x".repeat(70_000)).unwrap(); // too large, a bad id
        std::fs::write(base.join("Odd Id.md"), agent_file("Odd")).unwrap();
        std::fs::write(studio.join("Odd Id.md"), agent_file("Odd")).unwrap(); // a bad id, a clash
        std::fs::write(studio.join("product-manager.md"), "just text").unwrap(); // a clash, no front matter
        let c = AgentCatalog::load(&base, &studio).unwrap();
        let p: Vec<(&str, &str)> = c.problems.iter().map(|p| (p.file.as_str(), p.text.as_str())).collect();
        assert_eq!(
            p,
            [
                ("Bad Link.md", "Skipped: the file is a link."),
                ("Big Name.md", "Skipped: the file is larger than 64 KB."),
                ("Odd Id.md", "Skipped: the file name is not a valid id."),
                ("product-manager.md", "Same id as a bundled agent. Rename the file."),
                ("zk-steward.md", "Skipped: the file is a link."),
            ]
        );
        // A file that cannot be read is a problem of that file, not of the load. Root reads every file: no check then.
        let locked = studio.join("locked.md");
        std::fs::write(&locked, agent_file("Locked")).unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read(&locked).is_err() {
            let c = AgentCatalog::load(&base, &studio).unwrap();
            let text = "Skipped: the file has no front matter.".to_string();
            assert!(c.problems.contains(&CatalogProblem { file: "locked.md".to_string(), text }));
            assert!(!c.contains("locked"));
        }
    }

    #[test]
    fn broken_files_and_edge_values() {
        let (_d, base, studio) = dirs();
        std::fs::create_dir_all(studio.join("folder.md")).unwrap();
        std::fs::write(studio.join("latin.md"), b"---\nname: Caf\xe9\n---\n\nBody.\n").unwrap();
        let c = AgentCatalog::load(&base, &studio).unwrap();
        let p: Vec<(&str, &str)> = c.problems.iter().map(|p| (p.file.as_str(), p.text.as_str())).collect();
        let text = "Skipped: the file has no front matter.";
        assert_eq!(p, [("folder.md", text), ("latin.md", text)]);
        // The app never writes a file that the loader skips.
        let long = "x".repeat(70_000);
        let big = NewAgent { name: "Big", description: "d", prompt: &long };
        assert!(matches!(write_agent(&studio, &big, &|_| false).unwrap_err(), AgentFileError::TooLarge));
        // A line break in the name would break the front matter.
        let two = NewAgent { name: "Two\nlines", description: "d", prompt: "p" };
        assert!(matches!(write_agent(&studio, &two, &|_| false).unwrap_err(), AgentFileError::BadCharacter));
        // A description of 200 characters is fine. The count is in characters, not in bytes.
        let wide = "é".repeat(200);
        write_agent(&studio, &NewAgent { name: "Wide", description: &wide, prompt: "p" }, &|_| false).unwrap();
        assert_eq!(AgentCatalog::load(&base, &studio).unwrap().get("wide").unwrap().def.description, wide);
        // An update adds a missing line and changes only the first `name:` line.
        let ok = NewAgent { name: "N", description: "D", prompt: "P" };
        std::fs::write(studio.join("odd.md"), "---\nname: A\nname: B\n---\nOld.\n").unwrap();
        update_agent(&studio, "odd", &ok).unwrap();
        let odd = std::fs::read_to_string(studio.join("odd.md")).unwrap();
        assert_eq!(odd, "---\nname: \"N\"\nname: B\ndescription: \"D\"\n---\n\nP\n");
        // An update refuses a file that the loader skips: no front matter, not UTF-8, or larger than 64 KB.
        std::fs::write(studio.join("plain.md"), "just text").unwrap();
        std::fs::write(studio.join("huge.md"), format!("{}{long}", agent_file("Huge"))).unwrap();
        assert!(matches!(update_agent(&studio, "plain", &ok).unwrap_err(), AgentFileError::NoFrontMatter));
        assert!(matches!(update_agent(&studio, "latin", &ok).unwrap_err(), AgentFileError::NoFrontMatter));
        assert!(matches!(update_agent(&studio, "huge", &ok).unwrap_err(), AgentFileError::TooLarge));
        assert_eq!(std::fs::read_to_string(studio.join("plain.md")).unwrap(), "just text");
        assert!(std::fs::read(studio.join("huge.md")).unwrap().len() > 70_000);
        // No write leaves a temp file.
        let names: Vec<String> = std::fs::read_dir(&studio)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert!(names.iter().all(|n| n.ends_with(".md")), "{names:?}");
    }
}
