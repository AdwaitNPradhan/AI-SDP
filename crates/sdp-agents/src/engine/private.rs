//! Keeps the folders of this computer out of the files that go to the team.

use std::path::Path;

use serde_json::Value;

pub(super) struct PrivatePaths {
    /// (folder, the short form), the inner folders first.
    folders: Vec<(String, &'static str)>,
}

impl PrivatePaths {
    pub fn new(studio: &Path, home: Option<&Path>) -> PrivatePaths {
        let mut folders = vec![];
        for (path, short) in [Some((studio, ".")), home.map(|h| (h, "~"))].into_iter().flatten() {
            // A program can also report the real path of a linked folder. It goes first: it can hold
            // the other one as its end ("/private/var" and "/var").
            for path in [path.canonicalize().ok(), Some(path.to_path_buf())].into_iter().flatten() {
                let text = path.to_string_lossy().trim_end_matches('/').to_string();
                if !text.is_empty() && !folders.iter().any(|(f, _)| *f == text) {
                    folders.push((text, short));
                }
            }
        }
        PrivatePaths { folders }
    }

    pub fn hide(&self, text: &str) -> String {
        self.folders.iter().fold(text.to_string(), |text, (folder, short)| replace_folder(&text, folder, short))
    }

    /// The same for each text in a JSON value.
    pub fn hide_in(&self, value: Value) -> Value {
        match value {
            Value::String(s) => Value::String(self.hide(&s)),
            Value::Array(items) => items.into_iter().map(|v| self.hide_in(v)).collect(),
            Value::Object(map) => map.into_iter().map(|(k, v)| (k, self.hide_in(v))).collect(),
            other => other,
        }
    }
}

/// Replaces `folder`, but not a longer name that only starts with it ("/Users/ann" in "/Users/anna").
fn replace_folder(text: &str, folder: &str, short: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(folder) {
        let (before, after) = (&rest[..i], &rest[i + folder.len()..]);
        out.push_str(before);
        let longer_name = after.starts_with(|c: char| c.is_alphanumeric() || c == '-' || c == '_');
        out.push_str(if longer_name { folder } else { short });
        rest = after;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn folders_of_this_computer_are_short() {
        let p = PrivatePaths::new(Path::new("/Users/ann/studio"), Some(Path::new("/Users/ann/")));
        for (raw, hidden) in [
            ("read /Users/ann/studio/projects/a.md", "read ./projects/a.md"),
            ("/Users/ann/plan.md and /Users/ann.", "~/plan.md and ~."),
            ("/Users/anna/x and /Users/ann-b", "/Users/anna/x and /Users/ann-b"),
            ("inputs/plan.md", "inputs/plan.md"),
        ] {
            assert_eq!(p.hide(raw), hidden);
        }
        let v = json!({ "path": "/Users/ann/a", "n": 1, "list": [{ "p": "/Users/ann/studio" }] });
        assert_eq!(p.hide_in(v), json!({ "path": "~/a", "n": 1, "list": [{ "p": "." }] }));
        let none = PrivatePaths::new(Path::new("/"), None);
        assert_eq!(none.hide("/a/b"), "/a/b", "the root folder is no name");
    }
}
