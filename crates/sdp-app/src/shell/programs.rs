//! Finds a program when the app starts with a short PATH.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// Folders where a program can be when the PATH is short, in search order.
pub fn extra_dirs(home: &Path) -> Vec<PathBuf> {
    vec![
        home.join(".local/bin"),
        home.join(".claude/local"),
        "/opt/homebrew/bin".into(),
        "/usr/local/bin".into(),
        home.join(".npm-global/bin"),
        home.join(".bun/bin"),
        home.join(".volta/bin"),
        home.join(".cargo/bin"),
        "/usr/bin".into(),
        "/bin".into(),
    ]
}

/// The first file with this name that can run: in the folders of `path_var`, then in `extra`.
pub fn find_program(name: &str, path_var: Option<&OsStr>, extra: &[PathBuf]) -> Option<PathBuf> {
    if name.is_empty() || name.contains('/') {
        return None;
    }
    path_var
        .into_iter()
        .flat_map(std::env::split_paths)
        .chain(extra.iter().cloned())
        // Not a full path: skipped, because it depends on the current folder and each run has its own.
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|file| can_run(file))
}

/// A value of the settings: a full path is used as it is when it can run; a plain name is searched.
pub fn resolve_program(setting: &str, path_var: Option<&OsStr>, extra: &[PathBuf]) -> Option<PathBuf> {
    let setting = setting.trim();
    let full = Path::new(setting);
    if full.is_absolute() {
        return can_run(full).then(|| full.to_path_buf());
    }
    find_program(setting, path_var, extra)
}

/// `path_var`, then each folder of `extra` that exists and is not in it yet. Only full paths, as in `find_program`.
pub fn run_path(path_var: Option<&OsStr>, extra: &[PathBuf]) -> OsString {
    let mut dirs: Vec<PathBuf> =
        path_var.into_iter().flat_map(std::env::split_paths).filter(|dir| dir.is_absolute()).collect();
    for dir in extra {
        // A folder with a `:` in its name cannot be in a PATH.
        let fits = dir.is_absolute() && dir.is_dir() && std::env::join_paths([dir]).is_ok();
        if fits && !dirs.contains(dir) {
            dirs.push(dir.clone());
        }
    }
    std::env::join_paths(dirs).unwrap_or_default() // no part holds a `:`, so the join works
}

/// A file can run when it is a file (after links are followed) and has an execute bit.
fn can_run(file: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(file).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::slice::from_ref;

    fn exe(dir: &Path, name: &str) -> PathBuf {
        std::fs::create_dir_all(dir).unwrap();
        let p = dir.join(name);
        std::fs::write(&p, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    #[test]
    fn the_path_wins_then_the_extra_folders_in_order() {
        let d = tempfile::tempdir().unwrap();
        let (a, b, c) = (d.path().join("a"), d.path().join("b"), d.path().join("c"));
        std::fs::create_dir_all(&a).unwrap();
        let (in_b, in_c) = (exe(&b, "tool"), exe(&c, "tool"));
        let path = std::env::join_paths([&a, &c]).unwrap();
        assert_eq!(find_program("tool", Some(&path), from_ref(&b)), Some(in_c));
        assert_eq!(find_program("tool", Some(OsStr::new("")), &[b.clone(), c.clone()]), Some(in_b.clone()));
        assert_eq!(find_program("tool", None, from_ref(&a)), None);
        // A file that cannot run and a folder with the name do not count.
        std::fs::write(a.join("tool"), "x").unwrap();
        std::fs::set_permissions(a.join("tool"), std::fs::Permissions::from_mode(0o644)).unwrap();
        std::fs::create_dir_all(d.path().join("e/tool")).unwrap();
        assert_eq!(find_program("tool", None, &[a.clone(), d.path().join("e"), b.clone()]), Some(in_b));
        // A name with a folder part is not searched.
        assert_eq!(find_program("../b/tool", None, from_ref(&a)), None);
        assert_eq!(find_program("", None, &[b]), None);
    }

    #[test]
    fn a_folder_that_is_not_a_full_path_is_not_searched() {
        let d = tempfile::tempdir().unwrap();
        exe(d.path(), "tool");
        // The same folder, as a path from the current folder.
        let up: PathBuf = std::env::current_dir().unwrap().components().skip(1).map(|_| "..").collect();
        let rel = up.join(d.path().strip_prefix("/").unwrap());
        assert!(rel.is_relative() && rel.join("tool").is_file());
        assert_eq!(find_program("tool", Some(rel.as_os_str()), from_ref(&rel)), None);
    }

    #[test]
    fn a_setting_is_a_full_path_or_a_name() {
        let d = tempfile::tempdir().unwrap();
        let b = d.path().join("b");
        let in_b = exe(&b, "tool");
        assert_eq!(resolve_program(in_b.to_str().unwrap(), None, &[]), Some(in_b.clone()));
        assert_eq!(resolve_program(" tool ", None, from_ref(&b)), Some(in_b));
        assert_eq!(resolve_program("/no/such/tool", None, from_ref(&b)), None); // a full path is not searched
        assert_eq!(resolve_program("", None, &[b]), None);
    }

    #[test]
    fn run_path_adds_only_folders_that_exist_once() {
        let d = tempfile::tempdir().unwrap();
        let (a, b, missing) = (d.path().join("a"), d.path().join("b"), d.path().join("missing"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let path = std::env::join_paths([&a]).unwrap();
        let out = run_path(Some(&path), &[a.clone(), b.clone(), missing, b.clone()]);
        assert_eq!(std::env::split_paths(&out).collect::<Vec<_>>(), [a, b.clone()]);
        assert_eq!(std::env::split_paths(&run_path(None, from_ref(&b))).collect::<Vec<_>>(), [b]);
    }

    #[test]
    fn extra_folders_start_in_the_home_folder() {
        let dirs = extra_dirs(Path::new("/Users/someone"));
        assert_eq!(dirs[0], Path::new("/Users/someone/.local/bin"));
        assert_eq!(dirs.len(), 10);
        assert!(dirs.contains(&PathBuf::from("/opt/homebrew/bin")) && dirs.contains(&PathBuf::from("/usr/local/bin")));
        assert!(dirs.iter().all(|d| d.is_absolute()));
    }

    #[test]
    fn run_path_drops_folders_that_are_not_full_paths() {
        let d = tempfile::tempdir().unwrap();
        let path = std::env::join_paths([Path::new("."), Path::new("rel"), d.path()]).unwrap();
        let out = run_path(Some(&path), &[PathBuf::from(".")]);
        assert_eq!(std::env::split_paths(&out).collect::<Vec<_>>(), [d.path()]);
    }
}
