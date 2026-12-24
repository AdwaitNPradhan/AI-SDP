use std::fs;
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::{ChatMeta, MAIN_CHAT, Memory, ProjectConfig, StageKind, StageState, StageStatus, ThreadEntry, is_chat_id};

const RUNS_IGNORE: &str = "projects/*/runs/";

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{}", io_text(.0))]
    Io(#[from] std::io::Error),
    #[error("bad TOML: {0}")]
    Toml(String),
    #[error("bad JSON: {0}")]
    Json(String),
    #[error("project `{0}` already exists")]
    ProjectExists(String),
    #[error("unsafe file name `{0}`")]
    UnsafeName(String),
    #[error("there is no chat `{0}`")]
    NoChat(String),
}

impl StoreError {
    /// macOS, or the permissions of the folder, keeps the app out.
    pub fn refused(&self) -> bool {
        matches!(self, StoreError::Io(e) if e.kind() == ErrorKind::PermissionDenied)
    }

    pub fn by_macos(&self) -> bool {
        matches!(self, StoreError::Io(e) if by_macos(e))
    }
}

/// EPERM: the privacy rules of macOS keep the app out. The rights of the folder give EACCES.
pub fn by_macos(e: &std::io::Error) -> bool {
    e.raw_os_error() == Some(1)
}

fn io_text(e: &std::io::Error) -> String {
    match e.kind() {
        ErrorKind::PermissionDenied if !by_macos(e) => "AI-SDP has no right to use this file or folder".to_string(),
        ErrorKind::PermissionDenied => "macOS does not let AI-SDP use this file or folder".to_string(),
        _ => e.to_string(),
    }
}

/// True when macOS, or the permissions of the folder, keeps the app out. The first read of a protected folder waits
/// for the answer of the person to the question of macOS: never call it on the UI thread.
pub fn refused(dir: &Path) -> bool {
    fs::read_dir(dir).is_err_and(|e| e.kind() == ErrorKind::PermissionDenied)
}

/// `is_dir`, but a folder that the app may not see is an error, not "no".
fn dir_is_there(path: &Path) -> std::io::Result<bool> {
    match fs::metadata(path) {
        Ok(meta) => Ok(meta.is_dir()),
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => Ok(false),
        Err(e) => Err(e),
    }
}

/// The folder of a project, and its `project.toml` when it can be read.
pub type ProjectRead = (String, Result<ProjectConfig, StoreError>);

/// File store over the studio repo: `<root>/projects/<slug>/…`. Text files only.
#[derive(Debug, Clone)]
pub struct Studio {
    root: PathBuf,
}

impl Studio {
    pub fn open(root: &Path) -> Result<Studio, StoreError> {
        let studio = Studio { root: root.to_path_buf() };
        let gi = root.join(".gitignore");
        studio.guard(&gi)?;
        studio.guard(&root.join("projects"))?;
        fs::create_dir_all(root.join("projects"))?;
        let current = match fs::read(&gi) {
            Ok(b) => b,
            Err(e) if e.kind() == ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e.into()),
        };
        if !current.split(|b| *b == b'\n').any(|l| l.trim_ascii() == RUNS_IGNORE.as_bytes()) {
            let mut f = fs::OpenOptions::new().create(true).append(true).open(&gi)?;
            if !current.is_empty() && !current.ends_with(b"\n") {
                f.write_all(b"\n")?;
            }
            f.write_all(format!("{RUNS_IGNORE}\n").as_bytes())?;
        }
        Ok(studio)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn project_dir(&self, slug: &str) -> PathBuf {
        self.root.join("projects").join(slug)
    }

    pub fn stage_dir(&self, slug: &str, stage: StageKind) -> PathBuf {
        self.project_dir(slug).join("stages").join(stage.dir_name())
    }

    pub fn create_project(&self, cfg: &ProjectConfig) -> Result<(), StoreError> {
        check_slug(&cfg.slug)?;
        let dir = self.project_dir(&cfg.slug);
        self.guard(&dir)?;
        if dir.try_exists()? {
            return Err(StoreError::ProjectExists(cfg.slug.clone()));
        }
        write_atomic(&dir.join("project.toml"), to_toml(cfg)?.as_bytes())?;
        let discuss = StageState { status: StageStatus::Active, ..Default::default() };
        self.write_stage(&cfg.slug, StageKind::Discuss, &discuss)
    }

    /// Without the projects that the app may not read: Home names them, and the others stay.
    pub fn list_projects(&self) -> Result<Vec<ProjectConfig>, StoreError> {
        let read = self.each_project()?.into_iter().map(|(_, cfg)| cfg);
        let mut out =
            read.filter(|cfg| !cfg.as_ref().is_err_and(StoreError::refused)).collect::<Result<Vec<_>, _>>()?;
        out.sort_by(|a: &ProjectConfig, b| a.name.cmp(&b.name));
        Ok(out)
    }

    /// Each project folder with what its `project.toml` says, so that 1 broken project does not hide the others.
    pub fn each_project(&self) -> Result<Vec<ProjectRead>, StoreError> {
        let mut out = Vec::new();
        for entry in fs::read_dir(self.root.join("projects"))? {
            let entry = entry?;
            let dir_name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path().join("project.toml");
            if check_slug(&dir_name).is_err() || self.guard(&path).is_err() {
                continue;
            }
            // A project that the app may not read stays in the list, with its error.
            match fs::metadata(&path) {
                Ok(meta) if meta.is_file() => {}
                Err(e) if e.kind() == ErrorKind::PermissionDenied => {
                    out.push((dir_name, Err(e.into())));
                    continue;
                }
                _ => continue,
            }
            let cfg = fs::read_to_string(path).map_err(StoreError::from).and_then(|s| from_toml::<ProjectConfig>(&s));
            // A project.toml whose slug names another folder could steer writes elsewhere: skip it.
            if cfg.as_ref().is_ok_and(|c| c.slug != dir_name) {
                continue;
            }
            out.push((dir_name, cfg));
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(out)
    }

    pub fn read_project(&self, slug: &str) -> Result<ProjectConfig, StoreError> {
        let path = self.project_dir(slug).join("project.toml");
        self.checked(slug, &path)?;
        let cfg: ProjectConfig = from_toml(&fs::read_to_string(path)?)?;
        if cfg.slug != slug {
            return Err(StoreError::UnsafeName(cfg.slug));
        }
        Ok(cfg)
    }

    pub fn read_stage(&self, slug: &str, stage: StageKind) -> Result<StageState, StoreError> {
        let path = self.stage_dir(slug, stage).join("state.toml");
        self.checked(slug, &path)?;
        match fs::read_to_string(path) {
            Ok(s) => from_toml(&s),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(StageState::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn write_stage(&self, slug: &str, stage: StageKind, s: &StageState) -> Result<(), StoreError> {
        let path = self.stage_dir(slug, stage).join("state.toml");
        self.checked(slug, &path)?;
        write_atomic(&path, to_toml(s)?.as_bytes())?;
        Ok(())
    }

    pub fn append_thread(&self, slug: &str, stage: StageKind, e: &ThreadEntry) -> Result<(), StoreError> {
        self.append_chat(slug, stage, None, e)
    }

    /// Adds 1 line to a chat. `None` is Main.
    pub fn append_chat(
        &self,
        slug: &str,
        stage: StageKind,
        chat: Option<&str>,
        e: &ThreadEntry,
    ) -> Result<(), StoreError> {
        let dir = self.chat_dir(slug, stage, chat)?;
        self.checked(slug, &dir.join("thread.jsonl"))?;
        // A line must not bring back a chat that a sync removed: without `chat.toml` nobody sees it.
        if let Some(id) = chat.filter(|id| *id != MAIN_CHAT)
            && !dir.join("chat.toml").try_exists()?
        {
            return Err(StoreError::NoChat(id.to_string()));
        }
        fs::create_dir_all(&dir)?;
        let mut line = serde_json::to_string(e).map_err(|e| StoreError::Json(e.to_string()))?;
        line.push('\n');
        let mut f = fs::OpenOptions::new().create(true).append(true).read(true).open(dir.join("thread.jsonl"))?;
        cut_torn_tail(&mut f)?;
        f.write_all(line.as_bytes())?;
        f.sync_data()?;
        Ok(())
    }

    /// Reads the thread. A last line that does not parse was torn by a crash and is skipped.
    pub fn read_thread(&self, slug: &str, stage: StageKind) -> Result<Vec<ThreadEntry>, StoreError> {
        self.read_chat(slug, stage, None)
    }

    /// The lines of a chat. `None` is Main.
    pub fn read_chat(&self, slug: &str, stage: StageKind, chat: Option<&str>) -> Result<Vec<ThreadEntry>, StoreError> {
        let path = self.chat_dir(slug, stage, chat)?.join("thread.jsonl");
        self.checked(slug, &path)?;
        let raw = match fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e.into()),
        };
        let lines: Vec<&str> = raw.lines().filter(|l| !l.trim().is_empty()).collect();
        let mut out = Vec::with_capacity(lines.len());
        for (i, line) in lines.iter().enumerate() {
            match serde_json::from_str::<ThreadEntry>(line) {
                Ok(e) if crate::events::plausible(e.ts()) => out.push(e),
                Ok(_) => {}
                Err(_) if i + 1 == lines.len() => {}
                Err(e) => return Err(StoreError::Json(format!("thread line {}: {e}", i + 1))),
            }
        }
        Ok(out)
    }

    /// The folder of a chat. Every chat id goes through here, so a bad one never becomes a path.
    fn chat_dir(&self, slug: &str, stage: StageKind, chat: Option<&str>) -> Result<PathBuf, StoreError> {
        let dir = self.stage_dir(slug, stage);
        match chat {
            None | Some(MAIN_CHAT) => Ok(dir),
            Some(id) if is_chat_id(id) => Ok(dir.join("chats").join(id)),
            Some(id) => Err(StoreError::NoChat(id.to_string())),
        }
    }

    pub fn read_chat_meta(&self, slug: &str, stage: StageKind, chat: Option<&str>) -> Result<ChatMeta, StoreError> {
        let id = match chat {
            None | Some(MAIN_CHAT) => return Ok(ChatMeta::main()),
            Some(id) => id,
        };
        let path = self.chat_dir(slug, stage, chat)?.join("chat.toml");
        self.checked(slug, &path)?;
        let raw = match fs::read_to_string(path) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Err(StoreError::NoChat(id.to_string())),
            other => other?,
        };
        let meta: ChatMeta = from_toml(&raw)?;
        if meta.id != id {
            return Err(StoreError::NoChat(id.to_string()));
        }
        Ok(meta)
    }

    /// Main first, then the others by age. A folder with a damaged `chat.toml` is left out.
    pub fn list_chats(&self, slug: &str, stage: StageKind) -> Result<Vec<ChatMeta>, StoreError> {
        Ok(self.read_chats(slug, stage)?.0)
    }

    /// The chats of a stage, and the folders with a damaged `chat.toml`.
    pub fn read_chats(&self, slug: &str, stage: StageKind) -> Result<(Vec<ChatMeta>, Vec<String>), StoreError> {
        let dir = self.stage_dir(slug, stage).join("chats");
        self.checked(slug, &dir)?;
        let (mut chats, mut damaged) = (Vec::new(), Vec::new());
        if dir_is_there(&dir)? {
            for entry in fs::read_dir(dir)? {
                let entry = entry?;
                let id = entry.file_name().to_string_lossy().into_owned();
                if id == MAIN_CHAT {
                    continue;
                }
                match self.read_chat_meta(slug, stage, Some(&id)) {
                    Ok(meta) => chats.push(meta),
                    Err(_) if entry.path().join("chat.toml").try_exists().unwrap_or(true) => damaged.push(id),
                    // Not a chat, for example a file that the Finder made.
                    Err(_) => {}
                }
            }
        }
        chats.sort_by(|a, b| (a.created, &a.id).cmp(&(b.created, &b.id)));
        chats.insert(0, ChatMeta::main());
        Ok((chats, damaged))
    }

    pub fn create_chat(
        &self,
        slug: &str,
        stage: StageKind,
        title: &str,
        memory: Memory,
    ) -> Result<ChatMeta, StoreError> {
        let meta = ChatMeta::new(title, memory);
        self.write_chat(slug, stage, &meta)?;
        Ok(meta)
    }

    /// Takes back a chat that was made a moment ago and did not start.
    pub fn remove_chat(&self, slug: &str, stage: StageKind, id: &str) -> Result<(), StoreError> {
        if id == MAIN_CHAT {
            return Err(StoreError::NoChat(id.to_string()));
        }
        let dir = self.chat_dir(slug, stage, Some(id))?;
        self.checked(slug, &dir)?;
        Ok(fs::remove_dir_all(dir)?)
    }

    /// Main has no `chat.toml`.
    pub fn write_chat(&self, slug: &str, stage: StageKind, chat: &ChatMeta) -> Result<(), StoreError> {
        if chat.is_main() {
            return Err(StoreError::NoChat(chat.id.clone()));
        }
        let path = self.chat_dir(slug, stage, Some(&chat.id))?.join("chat.toml");
        self.checked(slug, &path)?;
        write_atomic(&path, to_toml(chat)?.as_bytes())?;
        Ok(())
    }

    /// Saves an attachment under `inputs/` with a safe, unique name.
    pub fn save_input(
        &self,
        slug: &str,
        stage: StageKind,
        file_name: &str,
        bytes: &[u8],
    ) -> Result<PathBuf, StoreError> {
        let name = sanitize_file_name(file_name).ok_or_else(|| StoreError::UnsafeName(file_name.to_string()))?;
        let dir = self.stage_dir(slug, stage).join("inputs");
        self.checked(slug, &dir.join(&name))?;
        let (stem, ext) = match name.rfind('.') {
            Some(i) if i > 0 => (&name[..i], &name[i..]),
            _ => (name.as_str(), ""),
        };
        let mut path = dir.join(&name);
        let mut n = 2;
        while path.try_exists()? {
            path = dir.join(format!("{stem} ({n}){ext}"));
            n += 1;
        }
        write_atomic(&path, bytes)?;
        Ok(path)
    }

    pub fn write_artifact(&self, slug: &str, stage: StageKind, rel: &str, bytes: &[u8]) -> Result<PathBuf, StoreError> {
        let path = self.stage_dir(slug, stage).join("artifacts").join(safe_rel(rel)?);
        self.checked(slug, &path)?;
        write_atomic(&path, bytes)?;
        Ok(path)
    }

    /// Writes a file under `inputs/` at a relative path (used to carry artifacts to the next stage).
    pub fn write_input(&self, slug: &str, stage: StageKind, rel: &str, bytes: &[u8]) -> Result<PathBuf, StoreError> {
        let path = self.stage_dir(slug, stage).join("inputs").join(safe_rel(rel)?);
        self.checked(slug, &path)?;
        write_atomic(&path, bytes)?;
        Ok(path)
    }

    /// The path of a stage input named in a thread entry (`inputs/<name>`): only a plain file in that folder.
    pub fn input_path(&self, slug: &str, stage: StageKind, rel: &str) -> Result<PathBuf, StoreError> {
        let rest = rel.strip_prefix("inputs/").ok_or_else(|| StoreError::UnsafeName(rel.to_string()))?;
        let path = self.stage_dir(slug, stage).join("inputs").join(safe_rel(rest)?);
        self.checked(slug, &path)?;
        if !fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()) {
            return Err(StoreError::UnsafeName(rel.to_string()));
        }
        Ok(path)
    }

    pub fn read_artifact(&self, slug: &str, stage: StageKind, rel: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.read_under(slug, stage, "artifacts", rel)
    }

    /// A file under `inputs/` at a relative path; None when it does not exist.
    pub fn read_input(&self, slug: &str, stage: StageKind, rel: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.read_under(slug, stage, "inputs", rel)
    }

    /// The size of a file under `inputs/` or `artifacts/`; None when it does not exist.
    pub fn file_size(&self, slug: &str, stage: StageKind, sub: &str, rel: &str) -> Result<Option<u64>, StoreError> {
        found(fs::metadata(self.path_under(slug, stage, sub, rel)?).map(|m| m.len()))
    }

    fn read_under(&self, slug: &str, stage: StageKind, sub: &str, rel: &str) -> Result<Option<Vec<u8>>, StoreError> {
        found(fs::read(self.path_under(slug, stage, sub, rel)?))
    }

    fn path_under(&self, slug: &str, stage: StageKind, sub: &str, rel: &str) -> Result<PathBuf, StoreError> {
        let path = self.stage_dir(slug, stage).join(safe_rel(sub)?).join(safe_rel(rel)?);
        self.checked(slug, &path)?;
        Ok(path)
    }

    /// Files under `<stage>/<sub>/`, recursive, as `/`-joined paths relative to `sub`, sorted.
    pub fn list_files(&self, slug: &str, stage: StageKind, sub: &str) -> Result<Vec<String>, StoreError> {
        let base = self.stage_dir(slug, stage).join(safe_rel(sub)?);
        self.checked(slug, &base)?;
        let mut out = Vec::new();
        if dir_is_there(&base)? {
            walk(&base, &base, &mut out)?;
        }
        out.sort();
        Ok(out)
    }
}

impl Studio {
    /// Valid slug, and no symlink between the studio root and `path`.
    fn checked(&self, slug: &str, path: &Path) -> Result<(), StoreError> {
        check_slug(slug)?;
        self.guard(path)
    }

    /// The studio repo is shared through git, which can carry symlinks: never write or read through one.
    fn guard(&self, path: &Path) -> Result<(), StoreError> {
        let rel = path.strip_prefix(&self.root).map_err(|_| StoreError::UnsafeName(path.display().to_string()))?;
        let mut cur = self.root.clone();
        for part in rel.components() {
            cur.push(part);
            if fs::symlink_metadata(&cur).is_ok_and(|m| m.file_type().is_symlink()) {
                return Err(StoreError::UnsafeName(cur.display().to_string()));
            }
        }
        Ok(())
    }
}

fn found<T>(result: std::io::Result<T>) -> Result<Option<T>, StoreError> {
    match result {
        Ok(v) => Ok(Some(v)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn check_slug(slug: &str) -> Result<(), StoreError> {
    if slug.is_empty() || crate::slugify(slug) != slug {
        return Err(StoreError::UnsafeName(slug.to_string()));
    }
    Ok(())
}

fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), StoreError> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        // Hidden names (`.DS_Store`, a temp file after a crash) are not files of the stage.
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let kind = entry.file_type()?; // does not follow symlinks
        let path = entry.path();
        if kind.is_dir() {
            walk(base, &path, out)?;
        } else if !kind.is_file() {
            continue;
        } else if let Ok(rel) = path.strip_prefix(base) {
            let parts: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
            out.push(parts.join("/"));
        }
    }
    Ok(())
}

/// Checks every `/`-separated part; refuses anything sanitising would change.
fn safe_rel(rel: &str) -> Result<PathBuf, StoreError> {
    let unsafe_name = || StoreError::UnsafeName(rel.to_string());
    if rel.is_empty() {
        return Err(unsafe_name());
    }
    let mut path = PathBuf::new();
    for part in rel.split('/') {
        if sanitize_file_name(part).as_deref() != Some(part) {
            return Err(unsafe_name());
        }
        path.push(part);
    }
    Ok(path)
}

/// Keeps only the last path part. `None` for empty names, `.`, `..` and hidden names.
pub fn sanitize_file_name(name: &str) -> Option<String> {
    let last = name.split(['/', '\\']).rfind(|p| !p.is_empty())?;
    if last.starts_with('.') {
        return None;
    }
    Some(last.chars().map(|c| if c.is_control() || c == ':' { '_' } else { c }).collect())
}

pub fn hash_file(path: &Path) -> std::io::Result<String> {
    let digest = Sha256::digest(fs::read(path)?);
    Ok(format!("sha256:{}", digest.iter().map(|b| format!("{b:02x}")).collect::<String>()))
}

/// Temp file in the same folder, then rename: a crash never leaves half a file.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().expect("store paths always have a parent");
    fs::create_dir_all(dir)?;
    let name = path.file_name().expect("store paths have a file name").to_string_lossy();
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let tmp = dir.join(format!(".{name}.tmp-{}-{nanos}", std::process::id()));
    {
        let mut f = fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_data()?;
    }
    fs::rename(&tmp, path)
}

fn to_toml<T: serde::Serialize>(v: &T) -> Result<String, StoreError> {
    toml::to_string(v).map_err(|e| StoreError::Toml(e.to_string()))
}

fn from_toml<T: serde::de::DeserializeOwned>(s: &str) -> Result<T, StoreError> {
    toml::from_str(s).map_err(|e| StoreError::Toml(e.to_string()))
}

/// A crash can leave a half-written last line. Cut it off, so the next entry starts on its own line
/// instead of being glued onto the torn one.
fn cut_torn_tail(f: &mut fs::File) -> std::io::Result<()> {
    use std::io::{Read, Seek, SeekFrom};
    let len = f.metadata()?.len();
    if len == 0 {
        return Ok(());
    }
    let mut last = [0u8; 1];
    f.seek(SeekFrom::Start(len - 1))?;
    f.read_exact(&mut last)?;
    if last[0] == b'\n' {
        return Ok(());
    }
    // Scan back in blocks for the last newline; keep everything up to and including it.
    let mut end = len;
    let mut buf = vec![0u8; 8192];
    while end > 0 {
        let start = end.saturating_sub(buf.len() as u64);
        let n = (end - start) as usize;
        f.seek(SeekFrom::Start(start))?;
        f.read_exact(&mut buf[..n])?;
        if let Some(pos) = buf[..n].iter().rposition(|b| *b == b'\n') {
            return f.set_len(start + pos as u64 + 1);
        }
        end = start;
    }
    f.set_len(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ChatSource;
    use crate::{ProjectConfig, RunPurpose, StageKind, StageStatus, ThreadEntry, Track};
    use chrono::Utc;

    /// A folder with mode 000 gives the same kind of error as a folder that macOS refuses.
    struct Closed(PathBuf);

    impl Closed {
        fn new(path: PathBuf) -> Closed {
            use std::os::unix::fs::PermissionsExt as _;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
            Closed(path)
        }
    }

    impl Drop for Closed {
        fn drop(&mut self) {
            use std::os::unix::fs::PermissionsExt as _;
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
        }
    }

    /// Nothing in a refused folder looks like "not there".
    #[test]
    fn a_refused_folder_is_an_error_and_never_empty() {
        let (dir, s) = studio();
        let (slug, stage) = ("acme-crm", StageKind::Discuss);
        s.create_project(&ProjectConfig::new("Acme CRM", "Acme", Track::Fixed)).unwrap();
        let chat = s.create_chat(slug, stage, "Prices", Memory::Shared).unwrap();
        s.save_input(slug, stage, "plan.md", b"x").unwrap();
        let no = |r: Result<(), StoreError>, what: &str| {
            let e = r.expect_err(what);
            assert!(e.refused(), "{what}: {e:?}");
            assert_eq!(e.to_string(), "AI-SDP has no right to use this file or folder");
        };
        assert!(!refused(dir.path()));
        let macos = StoreError::from(std::io::Error::from_raw_os_error(1));
        assert!(macos.refused() && macos.by_macos());
        assert_eq!(macos.to_string(), "macOS does not let AI-SDP use this file or folder");
        {
            let _closed = Closed::new(dir.path().to_path_buf());
            assert!(refused(dir.path()));
            no(Studio::open(dir.path()).map(drop), "open");
            no(s.list_projects().map(drop), "projects");
            no(s.read_chats(slug, stage).map(drop), "chats");
            no(s.read_chat(slug, stage, None).map(drop), "chat");
            no(s.list_files(slug, stage, "inputs").map(drop), "files");
            no(s.create_project(&ProjectConfig::new("Beta", "B", Track::Fixed)), "new project");
            let entry = ThreadEntry::System { ts: Utc::now(), text: "x".into() };
            no(s.append_chat(slug, stage, Some(&chat.id), &entry), "a line");
            no(s.save_input(slug, stage, "plan.md", b"y").map(drop), "a file");
            let (events, closed) = crate::events::read_events(&s.project_dir(slug));
            assert!(events.is_empty() && closed == [s.project_dir(slug).join("events")]);
        }
        // Only 1 project is refused: it has a name and an error, and the others stay.
        s.create_project(&ProjectConfig::new("Beta", "B", Track::Fixed)).unwrap();
        let _closed = Closed::new(s.project_dir(slug));
        let all = s.each_project().unwrap();
        assert!(matches!(&all[..], [(name, Err(e)), (_, Ok(_))] if name == slug && e.refused()), "{all:?}");
        let names: Vec<String> = s.list_projects().unwrap().into_iter().map(|p| p.slug).collect();
        assert_eq!(names, ["beta"]);
        assert!(!refused(&dir.path().join("missing")));
    }

    fn studio() -> (tempfile::TempDir, Studio) {
        let dir = tempfile::tempdir().unwrap();
        let s = Studio::open(dir.path()).unwrap();
        (dir, s)
    }
    fn acme() -> ProjectConfig {
        ProjectConfig::new("Acme CRM", "Acme", Track::Fixed)
    }

    #[test]
    fn input_path_only_allows_plain_input_files() {
        let (dir, s) = studio();
        s.create_project(&acme()).unwrap();
        s.save_input("acme-crm", StageKind::Discuss, "shot.png", b"png").unwrap();
        let ok = s.input_path("acme-crm", StageKind::Discuss, "inputs/shot.png").unwrap();
        assert!(ok.ends_with("stages/01-discuss/inputs/shot.png"), "{}", ok.display());
        for bad in [
            "inputs/../../../etc/passwd",
            "/etc/passwd",
            "artifacts/x.png",
            "inputs/missing.png",
            "inputs/",
            "shot.png",
        ] {
            assert!(s.input_path("acme-crm", StageKind::Discuss, bad).is_err(), "{bad}");
        }
        let outside = dir.path().join("outside.png");
        fs::write(&outside, b"x").unwrap();
        let link = s.stage_dir("acme-crm", StageKind::Discuss).join("inputs/link.png");
        std::os::unix::fs::symlink(&outside, link).unwrap();
        assert!(s.input_path("acme-crm", StageKind::Discuss, "inputs/link.png").is_err());
    }

    fn note(text: &str) -> ThreadEntry {
        ThreadEntry::System { ts: Utc::now(), text: text.into() }
    }

    #[test]
    fn main_chat_is_thread_jsonl() {
        let (_d, s) = studio();
        s.create_project(&acme()).unwrap();
        let (slug, stage) = ("acme-crm", StageKind::Discuss);
        s.append_chat(slug, stage, None, &note("a")).unwrap();
        s.append_chat(slug, stage, Some("main"), &note("b")).unwrap();
        assert_eq!(s.read_thread(slug, stage).unwrap().len(), 2);
        assert_eq!(s.read_chat(slug, stage, Some("main")).unwrap(), s.read_thread(slug, stage).unwrap());
        assert!(s.stage_dir(slug, stage).join("thread.jsonl").is_file());
        assert_eq!(s.list_chats(slug, stage).unwrap(), [ChatMeta::main()]);
        assert!(s.write_chat(slug, stage, &ChatMeta::main()).is_err());
    }

    #[test]
    fn chat_round_trip() {
        let (_d, s) = studio();
        s.create_project(&acme()).unwrap();
        let (slug, stage) = ("acme-crm", StageKind::Discuss);
        let mut chat = s.create_chat(slug, stage, "Pricing", Memory::Separate).unwrap();
        for text in ["a", "b"] {
            s.append_chat(slug, stage, Some(&chat.id), &note(text)).unwrap();
        }
        assert_eq!(s.read_chat(slug, stage, Some(&chat.id)).unwrap().len(), 2);
        assert!(s.read_thread(slug, stage).unwrap().is_empty());
        chat.sessions.insert("product-manager".into(), "s1".into());
        chat.brief = Some("Line 1\nLine 2".into());
        chat.from = vec![ChatSource { chat: "main".into(), items: Some(3) }];
        s.write_chat(slug, stage, &chat).unwrap();
        let toml = fs::read_to_string(s.stage_dir(slug, stage).join("chats").join(&chat.id).join("chat.toml")).unwrap();
        assert!(toml.contains("memory = \"separate\""), "{toml}");
        assert_eq!(s.list_chats(slug, stage).unwrap(), [ChatMeta::main(), chat]);
    }

    #[test]
    fn a_removed_chat_takes_no_lines() {
        let (_d, s) = studio();
        s.create_project(&acme()).unwrap();
        let (slug, stage) = ("acme-crm", StageKind::Discuss);
        let chat = s.create_chat(slug, stage, "Pricing", Memory::Separate).unwrap();
        s.append_chat(slug, stage, Some(&chat.id), &note("a")).unwrap();
        s.remove_chat(slug, stage, &chat.id).unwrap();
        let dir = s.stage_dir(slug, stage).join("chats").join(&chat.id);
        assert!(!dir.exists());
        assert!(matches!(s.append_chat(slug, stage, Some(&chat.id), &note("b")), Err(StoreError::NoChat(_))));
        assert!(!dir.exists());
        assert!(s.remove_chat(slug, stage, "main").is_err() && s.remove_chat(slug, stage, "../x").is_err());
        assert!(s.stage_dir(slug, stage).exists());
    }

    #[test]
    fn a_damaged_chat_does_not_hide_the_others() {
        let (_d, s) = studio();
        s.create_project(&acme()).unwrap();
        let (slug, stage) = ("acme-crm", StageKind::Discuss);
        let good = s.create_chat(slug, stage, "Good", Memory::Shared).unwrap();
        let bad = s.create_chat(slug, stage, "Bad", Memory::Shared).unwrap();
        let chats = s.stage_dir(slug, stage).join("chats");
        fs::write(chats.join(&bad.id).join("chat.toml"), "not toml = = =").unwrap();
        fs::create_dir(chats.join("c-0191e2b0-0000-7000-8000-000000000000")).unwrap();
        // A copy of a good file under another name does not count twice.
        let copy = chats.join("c-0191e2b0-0000-7000-8000-000000000001");
        fs::create_dir(&copy).unwrap();
        fs::copy(chats.join(&good.id).join("chat.toml"), copy.join("chat.toml")).unwrap();
        assert_eq!(s.list_chats(slug, stage).unwrap(), [ChatMeta::main(), good]);
    }

    #[test]
    fn bad_chat_id_refused() {
        let (dir, s) = studio();
        s.create_project(&acme()).unwrap();
        let (slug, stage) = ("acme-crm", StageKind::Discuss);
        for bad in ["../x", "", "c-1", "/etc"] {
            assert!(s.read_chat(slug, stage, Some(bad)).is_err(), "{bad}");
            assert!(s.append_chat(slug, stage, Some(bad), &note("a")).is_err(), "{bad}");
            assert!(s.read_chat_meta(slug, stage, Some(bad)).is_err(), "{bad}");
        }
        // A link in place of a chat folder is refused, as for every other path of the store.
        let chats = s.stage_dir(slug, stage).join("chats");
        fs::create_dir_all(&chats).unwrap();
        let id = "c-0191e2b0-0000-7000-8000-000000000002";
        std::os::unix::fs::symlink(dir.path(), chats.join(id)).unwrap();
        assert!(s.append_chat(slug, stage, Some(id), &note("a")).is_err());
    }

    #[test]
    fn create_and_list_project() {
        let (_d, s) = studio();
        s.create_project(&acme()).unwrap();
        let list = s.list_projects().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0], acme());
        assert_eq!(s.read_project("acme-crm").unwrap(), acme());
        let discuss = s.read_stage("acme-crm", StageKind::Discuss).unwrap();
        assert_eq!((discuss.status, discuss.version), (StageStatus::Active, 1));
        assert_eq!(s.read_stage("acme-crm", StageKind::Build).unwrap(), Default::default());
        assert!(s.stage_dir("acme-crm", StageKind::Discuss).ends_with("projects/acme-crm/stages/01-discuss"));
    }

    #[test]
    fn create_refuses_existing_slug() {
        let (_d, s) = studio();
        s.create_project(&acme()).unwrap();
        assert!(matches!(s.create_project(&acme()), Err(StoreError::ProjectExists(slug)) if slug == "acme-crm"));
    }

    #[test]
    fn open_adds_runs_to_gitignore_once() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".gitignore"), "notes.txt").unwrap(); // no trailing newline
        Studio::open(dir.path()).unwrap();
        Studio::open(dir.path()).unwrap();
        let gi = std::fs::read_to_string(dir.path().join(".gitignore")).unwrap();
        assert_eq!(gi.lines().collect::<Vec<_>>(), vec!["notes.txt", "projects/*/runs/"]);
        assert!(dir.path().join("projects").is_dir());
    }

    #[test]
    fn write_and_read_stage_state() {
        let (_d, s) = studio();
        s.create_project(&acme()).unwrap();
        let mut st = s.read_stage("acme-crm", StageKind::Discuss).unwrap();
        st.score = Some(86);
        st.sessions.insert("specialized-master-plan-architect".into(), "u1".into());
        s.write_stage("acme-crm", StageKind::Discuss, &st).unwrap();
        assert_eq!(s.read_stage("acme-crm", StageKind::Discuss).unwrap(), st);
    }

    #[test]
    fn sanitize_rejects_traversal() {
        assert_eq!(sanitize_file_name("../../etc/passwd").as_deref(), Some("passwd"));
        assert_eq!(sanitize_file_name("C:\\docs\\brief.pdf").as_deref(), Some("brief.pdf"));
        assert_eq!(sanitize_file_name(".."), None);
        assert_eq!(sanitize_file_name("."), None);
        assert_eq!(sanitize_file_name(""), None);
        assert_eq!(sanitize_file_name(".env"), None);
        assert_eq!(sanitize_file_name("a:b.pdf").as_deref(), Some("a_b.pdf"));
        assert_eq!(sanitize_file_name("tab\there.md").as_deref(), Some("tab_here.md"));
    }

    #[test]
    fn save_input_dedupes_names() {
        let (_d, s) = studio();
        s.create_project(&acme()).unwrap();
        let a = s.save_input("acme-crm", StageKind::Discuss, "brief.pdf", b"one").unwrap();
        let b = s.save_input("acme-crm", StageKind::Discuss, "brief.pdf", b"two").unwrap();
        let c = s.save_input("acme-crm", StageKind::Discuss, "../brief.pdf", b"three").unwrap();
        assert!(a.ends_with("inputs/brief.pdf"));
        assert!(b.ends_with("inputs/brief (2).pdf"));
        assert!(c.ends_with("inputs/brief (3).pdf"));
        assert_eq!(std::fs::read(&b).unwrap(), b"two");
        assert!(matches!(s.save_input("acme-crm", StageKind::Discuss, "..", b"x"), Err(StoreError::UnsafeName(_))));
    }

    #[test]
    fn write_artifact_refuses_unsafe_rel() {
        let (_d, s) = studio();
        s.create_project(&acme()).unwrap();
        assert!(matches!(
            s.write_artifact("acme-crm", StageKind::Discuss, "../x.md", b"x"),
            Err(StoreError::UnsafeName(_))
        ));
        assert!(matches!(
            s.write_artifact("acme-crm", StageKind::Discuss, "/etc/x.md", b"x"),
            Err(StoreError::UnsafeName(_))
        ));
        let p = s.write_artifact("acme-crm", StageKind::Discuss, "research/login.md", b"notes").unwrap();
        assert!(p.ends_with("artifacts/research/login.md"));
        assert_eq!(
            s.read_artifact("acme-crm", StageKind::Discuss, "research/login.md").unwrap().as_deref(),
            Some(&b"notes"[..])
        );
        assert_eq!(s.read_artifact("acme-crm", StageKind::Discuss, "nope.md").unwrap(), None);
        let size = |rel| s.file_size("acme-crm", StageKind::Discuss, "artifacts", rel);
        assert!(size("research/login.md").unwrap().is_some_and(|n| n > 0));
        assert_eq!(size("nope.md").unwrap(), None);
        assert!(size("../state.toml").is_err());
    }

    #[test]
    fn list_files_is_recursive_relative_and_sorted() {
        let (_d, s) = studio();
        s.create_project(&acme()).unwrap();
        s.write_artifact("acme-crm", StageKind::Discuss, "research/login.md", b"x").unwrap();
        s.write_artifact("acme-crm", StageKind::Discuss, "plan-review.json", b"{}").unwrap();
        assert_eq!(
            s.list_files("acme-crm", StageKind::Discuss, "artifacts").unwrap(),
            vec!["plan-review.json".to_string(), "research/login.md".to_string()]
        );
        assert!(s.list_files("acme-crm", StageKind::Discuss, "inputs").unwrap().is_empty());
        // A hidden file is not listed: `read_artifact` refuses its name, and Pass would stop.
        let dir = s.stage_dir("acme-crm", StageKind::Discuss).join("artifacts");
        for hidden in [".DS_Store", ".plan-review.json.tmp-1-2", "research/.DS_Store"] {
            fs::write(dir.join(hidden), b"x").unwrap();
        }
        assert_eq!(s.list_files("acme-crm", StageKind::Discuss, "artifacts").unwrap().len(), 2);
    }

    #[test]
    fn thread_round_trip() {
        let (_d, s) = studio();
        s.create_project(&acme()).unwrap();
        let e = ThreadEntry::run_started(Utc::now(), "r1", "a", RunPurpose::Research { feature: "Login".into() });
        s.append_thread("acme-crm", StageKind::Discuss, &e).unwrap();
        assert_eq!(s.read_thread("acme-crm", StageKind::Discuss).unwrap(), vec![e]);
    }

    /// Such a time panics when the app shows it in the local time zone.
    #[test]
    fn a_line_from_an_impossible_time_is_skipped() {
        let (_d, s) = studio();
        s.create_project(&acme()).unwrap();
        let line = |ts| ThreadEntry::System { ts, text: "x".into() };
        let now = Utc::now();
        for ts in [now, chrono::DateTime::<Utc>::MAX_UTC, chrono::DateTime::<Utc>::MIN_UTC] {
            s.append_thread("acme-crm", StageKind::Discuss, &line(ts)).unwrap();
        }
        assert_eq!(s.read_thread("acme-crm", StageKind::Discuss).unwrap(), [line(now)]);
    }

    #[test]
    fn read_thread_skips_torn_last_line() {
        let (_d, s) = studio();
        s.create_project(&acme()).unwrap();
        let e = ThreadEntry::System { ts: Utc::now(), text: "hi".into() };
        s.append_thread("acme-crm", StageKind::Discuss, &e).unwrap();
        s.append_thread("acme-crm", StageKind::Discuss, &e).unwrap();
        let path = s.stage_dir("acme-crm", StageKind::Discuss).join("thread.jsonl");
        let mut raw = std::fs::read(&path).unwrap();
        raw.extend_from_slice(b"{\"kind\":\"pers");
        std::fs::write(&path, &raw).unwrap();
        assert_eq!(s.read_thread("acme-crm", StageKind::Discuss).unwrap().len(), 2);
        // A bad line in the middle is an error, not silently dropped.
        let mut middle = b"garbage\n".to_vec();
        middle.extend_from_slice(&std::fs::read(&path).unwrap());
        std::fs::write(&path, middle).unwrap();
        assert!(s.read_thread("acme-crm", StageKind::Discuss).is_err());
    }

    #[test]
    fn append_after_torn_tail_keeps_thread_readable() {
        let (_d, s) = studio();
        s.create_project(&acme()).unwrap();
        let e = ThreadEntry::System { ts: Utc::now(), text: "hi".into() };
        s.append_thread("acme-crm", StageKind::Discuss, &e).unwrap();
        let path = s.stage_dir("acme-crm", StageKind::Discuss).join("thread.jsonl");
        let mut raw = std::fs::read(&path).unwrap();
        raw.extend_from_slice(b"{\"kind\":\"pers");
        std::fs::write(&path, &raw).unwrap();
        s.append_thread("acme-crm", StageKind::Discuss, &e).unwrap();
        s.append_thread("acme-crm", StageKind::Discuss, &e).unwrap();
        assert_eq!(s.read_thread("acme-crm", StageKind::Discuss).unwrap().len(), 3);
    }

    #[test]
    fn hash_file_is_prefixed_sha256() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.txt");
        std::fs::write(&p, "abc").unwrap();
        assert_eq!(hash_file(&p).unwrap(), "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn bad_slugs_are_refused_and_mismatched_projects_skipped() {
        let (d, s) = studio();
        s.create_project(&acme()).unwrap();
        assert!(matches!(s.read_stage("../x", StageKind::Discuss), Err(StoreError::UnsafeName(_))));
        assert!(matches!(s.read_project(".."), Err(StoreError::UnsafeName(_))));
        assert!(matches!(
            s.append_thread("a/b", StageKind::Discuss, &ThreadEntry::System { ts: Utc::now(), text: String::new() }),
            Err(StoreError::UnsafeName(_))
        ));
        // A project.toml whose slug points elsewhere is not listed.
        let mut evil = ProjectConfig::new("Evil", "x", Track::Fixed);
        evil.slug = "../../outside".into();
        std::fs::create_dir_all(d.path().join("projects/evil")).unwrap();
        std::fs::write(d.path().join("projects/evil/project.toml"), toml::to_string(&evil).unwrap()).unwrap();
        let names: Vec<String> = s.list_projects().unwrap().into_iter().map(|p| p.slug).collect();
        assert_eq!(names, vec!["acme-crm".to_string()]);
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_inside_the_studio_are_refused() {
        let (_d, s) = studio();
        s.create_project(&acme()).unwrap();
        let outside = tempfile::tempdir().unwrap();
        let artifacts = s.stage_dir("acme-crm", StageKind::Discuss).join("artifacts");
        std::fs::create_dir_all(artifacts.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(outside.path(), &artifacts).unwrap();
        assert!(matches!(
            s.write_artifact("acme-crm", StageKind::Discuss, "x.md", b"x"),
            Err(StoreError::UnsafeName(_))
        ));
        assert!(matches!(s.read_artifact("acme-crm", StageKind::Discuss, "x.md"), Err(StoreError::UnsafeName(_))));
        assert!(std::fs::read_dir(outside.path()).unwrap().next().is_none());
        // list_files never follows a link.
        std::fs::remove_file(&artifacts).unwrap();
        std::fs::create_dir_all(&artifacts).unwrap();
        std::os::unix::fs::symlink(outside.path(), artifacts.join("link")).unwrap();
        std::fs::write(outside.path().join("secret.txt"), "s").unwrap();
        assert!(s.list_files("acme-crm", StageKind::Discuss, "artifacts").unwrap().is_empty());
    }

    #[test]
    fn gitignore_that_is_not_utf8_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".gitignore"), b"bin\xff\n").unwrap();
        Studio::open(dir.path()).unwrap();
        let raw = std::fs::read(dir.path().join(".gitignore")).unwrap();
        assert!(raw.starts_with(b"bin\xff\n"));
        assert!(raw.ends_with(b"projects/*/runs/\n"));
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_gitignore_or_projects_is_refused() {
        let outside = tempfile::tempdir().unwrap();
        let target = outside.path().join("victim.txt");
        std::fs::write(&target, "keep").unwrap();
        let dir = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(&target, dir.path().join(".gitignore")).unwrap();
        assert!(matches!(Studio::open(dir.path()), Err(StoreError::UnsafeName(_))));
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "keep");

        let dangling = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path().join("missing"), dangling.path().join(".gitignore")).unwrap();
        assert!(matches!(Studio::open(dangling.path()), Err(StoreError::UnsafeName(_))));
        assert!(!outside.path().join("missing").exists());

        let linked = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), linked.path().join("projects")).unwrap();
        assert!(matches!(Studio::open(linked.path()), Err(StoreError::UnsafeName(_))));
    }
}
