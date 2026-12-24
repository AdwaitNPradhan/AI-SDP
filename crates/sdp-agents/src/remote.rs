//! What a text from git or from the CLI may show of a remote URL.

/// `text` with each URL and each `user@host:path` or `user:secret@host` word cut to its host, because a user name
/// can be a token. Use it before a text is cut: a part of a URL can look like a plain word.
pub(crate) fn redact(text: &str) -> String {
    let ends = |c: char| c.is_whitespace() || matches!(c, '\'' | '"');
    text.split_inclusive(ends)
        .map(|part| {
            let word = part.trim_end_matches(ends);
            redact_word(word) + &part[word.len()..]
        })
        .collect()
}

fn redact_word(word: &str) -> String {
    let shown = |host: &str, ok: bool| if ok && is_name(host) { host.to_string() } else { "the remote".to_string() };
    if let Some((before, rest)) = word.split_once("://") {
        let before = before.trim_end_matches(|c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'));
        let login = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let host = login.rsplit('@').next().unwrap_or_default();
        let (host, port) = host.split_once(':').unwrap_or((host, ""));
        // A port that is not a number means that the URL is not what it seems, so its "host" can be a user name.
        return redact_word(before) + &shown(host, port.bytes().all(|b| b.is_ascii_digit()));
    }
    let Some((user, rest)) = word.rsplit_once('@') else { return word.to_string() };
    match rest.split_once(':') {
        Some((host, path)) if !user.contains('/') => shown(host, true) + if path.is_empty() { ":" } else { "" },
        // `user:secret@host` with no scheme. An email address has no colon before the `@`.
        _ if user.contains(':') => shown(rest.split([':', '/', '?', '#']).next().unwrap_or_default(), true),
        _ => word.to_string(),
    }
}

/// A user or a host: only `A-Z a-z 0-9 . _ -`, not empty, and no `-` at the start, which ssh would read as an option.
fn is_name(text: &str) -> bool {
    !text.is_empty()
        && !text.starts_with('-')
        && text.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_login_with_no_scheme_loses_its_secret() {
        assert_eq!(redact("no 'person:MADE-UP@host.test/x.git' here"), "no 'host.test' here");
        assert_eq!(redact("person:MADE-UP@host.test:22/x.git"), "host.test");
        assert_eq!(redact("person:a/b@host.test"), "host.test");
        assert_eq!(redact("a:MADE-UP@one.test,https://two.test/x"), "the remotetwo.test");
        // No secret: an ssh address shows its host as before, and an email address stays.
        assert_eq!(redact("git@host.test:team/x.git"), "host.test");
        assert_eq!(redact("mail person@host.test at 10:30"), "mail person@host.test at 10:30");
    }
}
