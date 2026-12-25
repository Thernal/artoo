//! Why a job failed (Design round 96, W1): the end of its log as text, the runner's own lines around it left out, and
//! the place in the code it names.

/// How many lines of the end are shown, and how many go to an agent.
const SHOWN: usize = 10;
const SENT: usize = 80;

/// The end of a failed job's log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LogEnd {
    /// The last lines, the ones that say what went wrong marked.
    pub lines: Vec<(String, bool)>,
    /// The first place an error names, as the log writes it: `LoginState.kt`, 3.
    pub place: Option<(String, u32)>,
    /// More of the end, for an agent.
    pub sent: String,
}

/// The end of log `text` as GitLab's and GitHub's runners write it.
pub(crate) fn end_of(text: &str) -> LogEnd {
    let mut lines: Vec<String> = Vec::new();
    for raw in text.lines() {
        // GitLab's sections: what follows the job's own steps is the runner's.
        if let Some(section) = raw.split("section_start:").nth(1)
            && ["cleanup_file", "after_script", "upload_artifacts"]
                .iter()
                .any(|s| section.split(':').nth(1).is_some_and(|n| n.starts_with(s)))
        {
            break;
        }
        let line = plain(raw);
        // GitHub's last word on a step that failed; what is under it cleans up.
        if line.starts_with("##[error]Process completed") {
            break;
        }
        if line.starts_with("##[") && !line.starts_with("##[error]") {
            continue;
        }
        let line = line.trim_start_matches("##[error]").trim_end();
        if line.starts_with("ERROR: Job failed") || line.starts_with("Cleaning up project") {
            break;
        }
        lines.push(line.to_owned());
    }
    while lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }
    let sent = lines[lines.len().saturating_sub(SENT)..].join("\n");
    let place = (lines[lines.len().saturating_sub(SENT)..].iter())
        .filter(|l| wrong(l))
        .find_map(|l| place_in(l));
    let lines = lines
        .split_off(lines.len().saturating_sub(SHOWN))
        .into_iter()
        .map(|l| {
            let bad = wrong(&l);
            (l, bad)
        })
        .collect();
    LogEnd { lines, place, sent }
}

/// A line without its colours, the marks and the time a runner puts before it, as it reads after its last `\r`.
fn plain(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => {
                if chars.next_if_eq(&'[').is_some() {
                    while chars.next().is_some_and(|c| !c.is_ascii_alphabetic()) {}
                }
            }
            '\r' if chars.peek().is_some() => out.clear(),
            '\r' => {}
            c => out.push(c),
        }
    }
    // GitHub: `2026-12-25T09:14:02.1234567Z text`.
    match out.split_once("Z ") {
        Some((time, rest))
            if time.len() >= 19
                && time.starts_with("20")
                && time
                    .chars()
                    .all(|c| c.is_ascii_digit() || "-:.T".contains(c)) =>
        {
            rest.to_owned()
        }
        _ => out,
    }
}

fn wrong(line: &str) -> bool {
    let line = line.to_lowercase();
    let none = ["0 errors", "0 failed", "no error"]
        .iter()
        .any(|w| line.contains(w));
    !none
        && ["error", "failed", "failure", "fatal", "panicked", "exception"]
            .iter()
            .any(|w| line.contains(w))
        // `1 error, 0 warnings`: a count, not what went wrong.
        && !line.trim_start().starts_with(|c: char| c.is_ascii_digit())
}

/// `path.ext:12` in `line`.
fn place_in(line: &str) -> Option<(String, u32)> {
    line.split(|c: char| c.is_whitespace() || "()[]'\"`,".contains(c))
        .find_map(|word| {
            let mut parts = word.split(':');
            let path = parts.next()?;
            let line: u32 = parts.next()?.parse().ok().filter(|n| *n > 0)?;
            let name = path.rsplit('/').next()?;
            let (stem, ext) = name.rsplit_once('.')?;
            let ok = !stem.is_empty()
                && (1..=6).contains(&ext.len())
                && ext.chars().all(|c| c.is_ascii_alphanumeric())
                && ext.chars().any(|c| c.is_ascii_alphabetic());
            ok.then(|| (path.to_owned(), line))
        })
}

/// The one file of `files` the log means by `said`: its path, or the end of one, whatever folder the runner built in.
pub(crate) fn file_of(said: &str, files: &[String]) -> Option<String> {
    let said = said.trim_start_matches("./");
    if let Some(same) = files.iter().find(|f| *f == said) {
        return Some(same.clone());
    }
    let ends = |long: &str, short: &str| long.ends_with(&format!("/{short}"));
    let mut found = files.iter().filter(|f| ends(f, said) || ends(said, f));
    found.next().filter(|_| found.next().is_none()).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gitlab_s_end_is_the_job_s_own() {
        let text = "section_start:1:step_script\r\u{1b}[0K> Task :app:lintDebug\n\
            \u{1b}[31;1mLoginState.kt:3: error: unused import\u{1b}[0;m\n\n\
            1 error, 0 warnings\nBUILD FAILED in 38s\n\n\
            section_end:2:step_script\r\u{1b}[0Ksection_start:2:cleanup_file_variables\r\u{1b}[0KCleaning up project directory\n\
            ERROR: Job failed: exit code 1\n";
        let end = end_of(text);
        let lines: Vec<(&str, bool)> = (end.lines.iter()).map(|(l, b)| (l.as_str(), *b)).collect();
        assert_eq!(
            lines,
            [
                ("> Task :app:lintDebug", false),
                ("LoginState.kt:3: error: unused import", true),
                ("", false),
                ("1 error, 0 warnings", false),
                ("BUILD FAILED in 38s", true),
            ]
        );
        assert_eq!(end.place, Some(("LoginState.kt".into(), 3)));
    }

    #[test]
    fn github_s_times_and_groups_go() {
        let text = "2026-12-25T09:14:02.1234567Z ##[group]Run cargo test\n\
            2026-12-25T09:14:03.0000000Z error[E0308]: mismatched types\n\
            2026-12-25T09:14:03.0000000Z   --> src/pay/retry.rs:12:5\n\
            2026-12-25T09:14:03.0000000Z error: could not compile, see src/pay/retry.rs:12\n\
            2026-12-25T09:14:04.0000000Z ##[error]Process completed with exit code 101.\n\
            2026-12-25T09:14:05.0000000Z Post job cleanup.\n";
        let end = end_of(text);
        assert_eq!(end.lines.len(), 3);
        assert_eq!(
            end.lines[0],
            ("error[E0308]: mismatched types".into(), true)
        );
        assert_eq!(end.place, Some(("src/pay/retry.rs".into(), 12)));
        assert_eq!(end_of("").lines, []);
    }

    #[test]
    fn a_file_is_found_by_its_end_when_it_is_the_only_one() {
        let files = ["app/a/Login.kt", "app/b/Login.kt", "app/a/State.kt"].map(String::from);
        assert_eq!(
            file_of("State.kt", &files).as_deref(),
            Some("app/a/State.kt")
        );
        assert_eq!(
            file_of("/builds/x/app/a/Login.kt", &files).as_deref(),
            Some("app/a/Login.kt")
        );
        assert_eq!(file_of("Login.kt", &files), None, "two by that name");
    }
}
