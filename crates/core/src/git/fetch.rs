//! `git fetch`, run with the `git` CLI so the user's SSH agent, credential helpers and VPN routes
//! work unchanged. What Artoo writes to a repository on its own: remote-tracking refs and objects,
//! and a merge request's head fetched to `refs/artoo/requests/<n>` when its branch is not here
//! (#114) or its head the host compares is not (#145); the working tree's writes on the user's
//! press are `write`'s. The app's background fetch
//! (`ui::fetch`) and the MCP server's request reading (#150) both go through it.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(90);

/// What `explain` says of a fetch the remote refused on its credentials.
const REFUSED: &str = "The remote refused the credentials";

/// A token that can read a repository over HTTPS (#261): the user name its host takes with it (`oauth2` on GitLab,
/// `x-access-token` on GitHub) and the token.
pub struct Token {
    pub user: &'static str,
    pub secret: String,
}

/// The host's token for a web remote: the hosts' (`set_tokens`), so the core names no host.
type Tokens = Box<dyn Fn(&crate::git::WebRemote) -> Option<Token> + Send + Sync>;

static TOKENS: OnceLock<Tokens> = OnceLock::new();

/// Where a fetch git's own way in was refused asks for the host's token (#261): set once, by the hosts.
pub fn set_tokens(
    tokens: impl Fn(&crate::git::WebRemote) -> Option<Token> + Send + Sync + 'static,
) {
    let _ = TOKENS.set(Box::new(tokens));
}

/// `git fetch --prune` of the web remote in `root` (the one the host's pages are about; the others
/// are not asked); every remote only when none is the web one. The error is a sentence a person can
/// act on.
pub fn all(root: &Path) -> Result<(), String> {
    match web_remote(root) {
        Ok(remote) => fetch_from(root, &remote, &[], true),
        Err(_) => git_fetch(root, &["--all", "--prune"], &[]),
    }
}

/// Request `iid`'s head, from where the host keeps it, to `git::request_ref` (#114): a merged or
/// closed request whose branch is gone, or a fork's. GitLab may delete that ref a while after the
/// merge; then `head`, the commit the host names, is asked for itself (#145). Blocks; run it off
/// the main thread.
pub fn fetch_request(
    root: &Path,
    iid: u64,
    github: bool,
    head: Option<&str>,
) -> Result<(), String> {
    let remote = web_remote(root)?;
    let from = if github {
        format!("refs/pull/{iid}/head")
    } else {
        format!("refs/merge-requests/{iid}/head")
    };
    let to = crate::git::request_ref(iid);
    let spec = format!("+{from}:{to}");
    fetch_from(root, &remote, &[spec], false).or_else(|e| match head {
        Some(sha) => fetch_from(root, &remote, &[format!("+{sha}:{to}")], false),
        None => Err(e),
    })
}

/// Branch `name` of the project's remote, to its remote-tracking ref: a request's target whose
/// base the host compares from is not here (#145). Blocks; run it off the main thread.
pub fn fetch_branch(root: &Path, name: &str) -> Result<(), String> {
    let remote = web_remote(root)?;
    let spec = format!("+refs/heads/{name}:refs/remotes/{remote}/{name}");
    fetch_from(root, &remote, &[spec], false)
}

/// Branch `name` pushed to the project's remote, its upstream set (`git push -u <remote> <name>`): a new request asked
/// for a branch the host has not got, or not all of (the owner, 2026-11-26: Create pushes first). No force: a branch
/// that went another way on the remote is refused, said in git's words. Blocks; run it off the main thread.
pub fn push_branch(root: &Path, name: &str) -> Result<(), String> {
    push(root, name, None)
}

/// Branch `name` pushed over what the remote has, rewritten here (asked first): only while the remote's is still at
/// `seen`, its tip as last fetched, so a commit that came since is never lost.
pub fn push_over(root: &Path, name: &str, seen: git2::Oid) -> Result<(), String> {
    push(root, name, Some(seen))
}

fn push(root: &Path, name: &str, over: Option<git2::Oid>) -> Result<(), String> {
    let remote = web_remote(root)?;
    let mut child = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["push", "--quiet", "--set-upstream"])
        .args(over.map(|seen| format!("--force-with-lease=refs/heads/{name}:{seen}")))
        .arg(&remote)
        .arg(format!("refs/heads/{name}:refs/heads/{name}"))
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "git is not installed".to_owned())?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            // A push carries more than a fetch's ask: twice its time.
            Ok(None) if started.elapsed() > 2 * TIMEOUT => {
                let _ = child.kill();
                return Err("The remote did not answer in time — is the VPN on?".to_owned());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(200)),
            Err(e) => return Err(e.to_string()),
        }
    };
    if status.success() {
        return Ok(());
    }
    let mut stderr = String::new();
    if let Some(mut pipe) = child.stderr.take() {
        let _ = std::io::Read::read_to_string(&mut pipe, &mut stderr);
    }
    if stderr.contains("stale info") {
        return Err(format!(
            "{remote} has commits you have not seen: fetch and look first"
        ));
    }
    if stderr.contains("[rejected]") || stderr.contains("non-fast-forward") {
        return Err(format!(
            "{name} went another way on {remote}: pull or rebase it first"
        ));
    }
    Err(explain(&stderr))
}

fn web_remote(root: &Path) -> Result<String, String> {
    crate::git::Repo::open(root)
        .ok()
        .and_then(|r| r.web_remote_name())
        .ok_or_else(|| "The repository has no remote".to_owned())
}

/// `git fetch` of remote `remote` in `root`, with `specs` (none: the remote's own), `prune` letting go of what it no
/// longer has. Refused on its credentials, it is asked again over HTTPS with the host's token where the hosts have one
/// (#261) — passed to that one command in its environment, never written to the repository's config or its remote's
/// URL; refused still, the error names the SSH key and what fixes it.
fn fetch_from(root: &Path, remote: &str, specs: &[String], prune: bool) -> Result<(), String> {
    let mut args: Vec<&str> = Vec::new();
    if prune {
        args.push("--prune");
    }
    args.push(remote);
    args.extend(specs.iter().map(String::as_str));
    let refused = match git_fetch(root, &args, &[]) {
        Err(e) if e == REFUSED => e,
        done => return done,
    };
    let repo = crate::git::Repo::open(root).ok();
    let url = repo.as_ref().and_then(|r| r.remote_url(remote));
    let web = url.as_deref().and_then(crate::git::WebRemote::parse);
    let token = web.as_ref().and_then(|web| {
        TOKENS
            .get()
            .and_then(|tokens| tokens(web))
            .map(|t| (web, t))
    });
    let tried = token.is_some();
    if let Some((web, token)) = token {
        // The remote's own refspec, where it has one of its own: its branches under its name.
        let own = format!("+refs/heads/*:refs/remotes/{remote}/*");
        let mut args: Vec<&str> = Vec::new();
        if prune {
            args.push("--prune");
        }
        let https = format!("{}.git", web.base);
        args.push(&https);
        match specs.is_empty() {
            true => args.push(&own),
            false => args.extend(specs.iter().map(String::as_str)),
        }
        let header = format!("Authorization: Basic {}", basic(token.user, &token.secret));
        let env = [
            ("GIT_CONFIG_COUNT", "2"),
            ("GIT_CONFIG_KEY_0", "http.extraHeader"),
            ("GIT_CONFIG_VALUE_0", header.as_str()),
            // No helper of the user's is asked, nor told the token.
            ("GIT_CONFIG_KEY_1", "credential.helper"),
            ("GIT_CONFIG_VALUE_1", ""),
        ];
        if git_fetch(root, &args, &env).is_ok() {
            return Ok(());
        }
    }
    Err(url
        .as_deref()
        .and_then(|url| ssh_refused(url, tried))
        .unwrap_or(refused))
}

/// `user:secret` as HTTP's Basic sign-in carries it.
fn basic(user: &str, secret: &str) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(format!("{user}:{secret}"))
}

/// What a fetch over SSH from `url` refused on its credentials says (#261): the key ssh offers, and that it needs a
/// passphrase no fetch in the background can ask for, or that the host refused it; `tried`, the host's token could
/// not read the repository either. `None` for a remote not over SSH, or a key not found.
fn ssh_refused(url: &str, tried: bool) -> Option<String> {
    let (target, port) = ssh_target(url)?;
    let mut ask = Command::new("ssh");
    ask.arg("-G");
    if let Some(port) = &port {
        ask.args(["-p", port]);
    }
    let said = ask.arg(&target).stderr(Stdio::null()).output().ok()?;
    let key = identity(&String::from_utf8_lossy(&said.stdout))?;
    let shown = shown_path(&key);
    let host = target.rsplit_once('@').map_or(target.as_str(), |(_, h)| h);
    let mut out = match std::fs::read_to_string(&key).is_ok_and(|text| has_passphrase(&text)) {
        true => {
            let add = if cfg!(target_os = "macos") {
                format!("ssh-add --apple-use-keychain {shown}")
            } else {
                format!("ssh-add {shown}")
            };
            format!(
                "The SSH key {shown} needs its passphrase, which a fetch in the background can't ask for — add it once: {add}"
            )
        }
        false => format!("{host} refused the SSH key {shown}"),
    };
    if tried {
        out.push_str(" · the host's token could not read the repository either");
    }
    Some(out)
}

/// The user and host ssh is asked with for `url`, and its port: `git@host:group/p.git` and
/// `ssh://git@host:2222/group/p.git`; `None` for a remote not over SSH.
fn ssh_target(url: &str) -> Option<(String, Option<String>)> {
    let url = url.trim();
    if let Some(rest) = url.strip_prefix("ssh://") {
        let place = rest.split('/').next()?;
        return Some(match place.rsplit_once(':') {
            Some((target, port)) => (target.to_owned(), Some(port.to_owned())),
            None => (place.to_owned(), None),
        });
    }
    if url.contains("://") {
        return None;
    }
    // scp-like: user@host:path
    let (target, _) = url.split_once(':')?;
    (!target.is_empty()).then(|| (target.to_owned(), None))
}

/// The first key file `ssh -G` names that is there.
fn identity(said: &str) -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    said.lines()
        .filter_map(|l| l.strip_prefix("identityfile "))
        .map(|f| match (f.strip_prefix("~/"), &home) {
            (Some(rest), Some(home)) => home.join(rest),
            _ => PathBuf::from(f),
        })
        .find(|f| f.is_file())
}

/// `path` as a person types it: under the home folder as `~/`.
fn shown_path(path: &Path) -> String {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    match home.and_then(|h| path.strip_prefix(h).ok().map(Path::to_path_buf)) {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// Whether a private key's text is locked with a passphrase: an old PEM key says `ENCRYPTED`; an OpenSSH one names
/// a cipher other than `none` after its magic.
fn has_passphrase(text: &str) -> bool {
    if text.contains("ENCRYPTED") {
        return true;
    }
    let body: String = text
        .lines()
        .filter(|l| !l.starts_with("-----"))
        .collect::<Vec<_>>()
        .concat();
    use base64::Engine as _;
    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(body.trim()) else {
        return false;
    };
    let Some(rest) = bytes.strip_prefix(b"openssh-key-v1\0") else {
        return false;
    };
    let Some(len) = rest.get(..4) else {
        return false;
    };
    let len = u32::from_be_bytes([len[0], len[1], len[2], len[3]]) as usize;
    rest.get(4..4 + len).is_some_and(|cipher| cipher != b"none")
}

/// `git fetch --quiet` with `args` in `root`, `env` given to it alone, given up after `TIMEOUT`.
fn git_fetch(root: &Path, args: &[&str], env: &[(&str, &str)]) -> Result<(), String> {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["fetch", "--quiet"])
        .args(args)
        .envs(env.iter().copied())
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "git is not installed".to_owned())?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() > TIMEOUT => {
                let _ = child.kill();
                return Err("The remote did not answer in time — is the VPN on?".to_owned());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(200)),
            Err(e) => return Err(e.to_string()),
        }
    };
    if status.success() {
        return Ok(());
    }
    let mut stderr = String::new();
    if let Some(mut pipe) = child.stderr.take() {
        let _ = std::io::Read::read_to_string(&mut pipe, &mut stderr);
    }
    Err(explain(&stderr))
}

fn explain(stderr: &str) -> String {
    let lower = stderr.to_lowercase();
    if [
        "could not resolve",
        "timed out",
        "connection refused",
        "network is unreachable",
        "no route",
    ]
    .iter()
    .any(|p| lower.contains(p))
    {
        // With several remotes `--all` names each it could not fetch; with one, it is the one.
        let named: Vec<&str> = stderr
            .lines()
            .filter_map(|l| l.trim().strip_prefix("error: could not fetch "))
            .filter_map(|rest| rest.split_whitespace().next())
            .map(|name| name.trim_matches('\''))
            .collect();
        let remote = if named.is_empty() {
            "the remote".to_owned()
        } else {
            named.join(", ")
        };
        format!("Can't reach {remote} — is the VPN on?")
    } else if [
        "permission denied",
        "authentication failed",
        "could not read username",
    ]
    .iter()
    .any(|p| lower.contains(p))
    {
        REFUSED.to_owned()
    } else {
        stderr
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("git fetch failed")
            .trim()
            .to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(dir: &Path, args: &[&str]) {
        let ok = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
            .args(args)
            .stdout(Stdio::null())
            .status()
            .unwrap()
            .success();
        assert!(ok, "git {args:?}");
    }

    #[test]
    fn a_fetch_brings_in_the_remote_and_a_missing_remote_says_why() {
        let tmp = tempfile::TempDir::new().unwrap();
        let (origin, clone) = (tmp.path().join("origin"), tmp.path().join("clone"));
        std::fs::create_dir(&origin).unwrap();
        git(&origin, &["init", "-q", "-b", "main"]);
        git(&origin, &["commit", "-q", "--allow-empty", "-m", "one"]);
        let status = Command::new("git")
            .args(["clone", "-q"])
            .arg(&origin)
            .arg(&clone)
            .status()
            .unwrap();
        assert!(status.success());

        git(&origin, &["commit", "-q", "--allow-empty", "-m", "two"]);
        all(&clone).unwrap();
        let repo = crate::git::Repo::open(&clone).unwrap();
        let tip = repo.resolve("origin/main").unwrap();
        assert_eq!(tip, repo.resolve("FETCH_HEAD").unwrap());

        std::fs::remove_dir_all(&origin).unwrap();
        assert!(all(&clone).is_err());
    }

    #[test]
    fn only_the_web_remote_is_fetched() {
        let tmp = tempfile::TempDir::new().unwrap();
        let (other, clone) = (tmp.path().join("other"), tmp.path().join("clone"));
        std::fs::create_dir(&other).unwrap();
        git(&other, &["init", "-q", "-b", "main"]);
        git(&other, &["commit", "-q", "--allow-empty", "-m", "one"]);
        std::fs::create_dir(&clone).unwrap();
        git(&clone, &["init", "-q", "-b", "main"]);
        git(
            &clone,
            &["remote", "add", "origin", "git@github.com:me/app.git"],
        );
        git(&clone, &["remote", "add", "other", other.to_str().unwrap()]);
        // origin is unreachable here, so a fetch of it fails; the reachable `other` stays untouched.
        assert!(all(&clone).is_err());
        let repo = crate::git::Repo::open(&clone).unwrap();
        assert!(repo.resolve("other/main").is_err());
    }

    #[test]
    fn errors_are_put_in_plain_words() {
        assert!(explain("ssh: Could not resolve hostname git.example").contains("VPN"));
        assert!(explain("git@host: Permission denied (publickey).").contains("credentials"));
        assert_eq!(explain("\nfatal: odd\n"), "fatal: odd");
        // Of several remotes, the one not reached is named.
        assert_eq!(
            explain(
                "ssh: Could not resolve hostname git.example\nfatal: Could not read from remote \
                 repository.\nerror: could not fetch upstream\n"
            ),
            "Can't reach upstream — is the VPN on?"
        );
    }

    #[test]
    fn the_ssh_target_and_port_come_from_either_form_and_https_has_none() {
        assert_eq!(
            ssh_target("git@gitlab.example.com:group/p.git"),
            Some(("git@gitlab.example.com".to_owned(), None))
        );
        assert_eq!(
            ssh_target("ssh://git@gitlab.example.com:2222/group/p.git"),
            Some(("git@gitlab.example.com".to_owned(), Some("2222".to_owned())))
        );
        assert_eq!(ssh_target("https://gitlab.example.com/group/p.git"), None);
    }

    #[test]
    fn a_key_with_a_cipher_or_an_encrypted_pem_has_a_passphrase() {
        use base64::Engine as _;
        let key = |cipher: &[u8]| {
            let mut bytes = b"openssh-key-v1\0".to_vec();
            bytes.extend((cipher.len() as u32).to_be_bytes());
            bytes.extend(cipher);
            bytes.extend(b"rest of the key");
            format!(
                "-----BEGIN OPENSSH PRIVATE KEY-----\n{}\n-----END OPENSSH PRIVATE KEY-----\n",
                base64::engine::general_purpose::STANDARD.encode(bytes)
            )
        };
        assert!(has_passphrase(&key(b"aes256-ctr")));
        assert!(!has_passphrase(&key(b"none")));
        assert!(has_passphrase(
            "-----BEGIN RSA PRIVATE KEY-----\nProc-Type: 4,ENCRYPTED\n"
        ));
        assert!(!has_passphrase("not a key"));
    }

    #[test]
    fn basic_carries_the_user_and_the_token() {
        assert_eq!(basic("oauth2", "t0k"), "b2F1dGgyOnQwaw==");
    }
}
