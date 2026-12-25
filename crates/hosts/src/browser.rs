//! Signing in in the browser (Design round 98): GitHub's code, typed on github.com, and gitlab.com's sign-in that comes
//! back to this computer (OAuth with PKCE). Offered only on those two and only when this build knows Artoo's
//! application there (`ARTOO_GITHUB_APP`, `ARTOO_GITLAB_APP` as it is built): a company's own GitLab does not know
//! Artoo. Neither application has a secret. Everything here waits on the network: off the window's thread.

use artoo_core::git::WebRemote;
use artoo_core::http;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How long a sign-in waits for the browser at most.
const PATIENCE: Duration = Duration::from_secs(600);
/// A token is renewed this long before its end.
const EARLY: u64 = 120;

/// Artoo's application on `remote`'s host, when this build knows one there; the connect checks' fixture says it in
/// `web.txt` (`<host> <code>`).
pub fn app(remote: &WebRemote) -> Option<String> {
    let host = crate::hosts::of(remote).host();
    if crate::connect::fixture().is_some() {
        return fixture_code(&host).map(|_| "fixture".to_owned());
    }
    let id = match host.as_str() {
        "github.com" => option_env!("ARTOO_GITHUB_APP"),
        "gitlab.com" => option_env!("ARTOO_GITLAB_APP"),
        _ => None,
    };
    id.filter(|id| !id.is_empty()).map(str::to_owned)
}

fn fixture_code(host: &str) -> Option<String> {
    let text = std::fs::read_to_string(crate::connect::fixture()?.join("web.txt")).ok()?;
    text.lines()
        .filter_map(|l| l.split_once(' '))
        .find(|(at, _)| *at == host)
        .map(|(_, code)| code.trim().to_owned())
}

/// A sign-in under way: the page the browser opens and, on GitHub, the code typed there.
pub struct SignIn {
    pub page: String,
    pub code: Option<String>,
    app: String,
    how: How,
}

enum How {
    /// GitHub's device code, asked about every so many seconds.
    Device { device: String, every: u64 },
    /// The browser comes back here; what it brings is proved with `verifier`.
    Back {
        listener: TcpListener,
        redirect: String,
        state: String,
        verifier: String,
    },
    /// The checks': it waits until it is cancelled.
    Fixture,
}

/// What signing in gave; `renew` and its end where the token does not last (GitLab's two hours).
pub struct Signed {
    pub token: String,
    pub renew: Option<(String, u64)>,
}

/// Starts signing in to `remote`'s host.
pub fn start(remote: &WebRemote) -> Result<SignIn, String> {
    let host = crate::hosts::of(remote).host();
    let app = app(remote).ok_or_else(|| format!("{host} does not know Artoo"))?;
    if let Some(code) = fixture_code(&host) {
        return Ok(SignIn {
            page: format!("https://{host}/login/device"),
            code: remote.github.then_some(code),
            app,
            how: How::Fixture,
        });
    }
    if remote.github {
        let said = post(
            &format!("https://{host}/login/device/code"),
            &[
                ("client_id", app.clone()),
                ("scope", "repo read:user".into()),
            ],
        )?;
        let text = |key: &str| said[key].as_str().map(str::to_owned);
        let (Some(device), Some(code), Some(page)) = (
            text("device_code"),
            text("user_code"),
            text("verification_uri"),
        ) else {
            return Err(why(&said, &host));
        };
        return Ok(SignIn {
            page,
            code: Some(code),
            app,
            how: How::Device {
                device,
                every: said["interval"].as_u64().unwrap_or(5).max(1),
            },
        });
    }
    let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string())?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect = format!("http://127.0.0.1:{port}/");
    let (state, verifier) = (random()?, random()?);
    let page = format!(
        "https://{host}/oauth/authorize?client_id={app}&redirect_uri=http%3A%2F%2F127.0.0.1%3A{port}%2F\
         &response_type=code&scope=api&state={state}&code_challenge={}&code_challenge_method=S256",
        challenge(&verifier)
    );
    Ok(SignIn {
        page,
        code: None,
        app,
        how: How::Back {
            listener,
            redirect,
            state,
            verifier,
        },
    })
}

impl SignIn {
    /// Waits for the browser: the token, none when `cancelled`, or why not.
    pub fn wait(
        &self,
        remote: &WebRemote,
        cancelled: &AtomicBool,
    ) -> Result<Option<Signed>, String> {
        let host = crate::hosts::of(remote).host();
        let start = Instant::now();
        let gone = || cancelled.load(Ordering::Relaxed);
        let late = || start.elapsed() > PATIENCE;
        match &self.how {
            How::Fixture => {
                while !gone() {
                    std::thread::sleep(Duration::from_millis(50));
                }
                Ok(None)
            }
            How::Device { device, every } => {
                let mut every = *every;
                loop {
                    let next = Instant::now() + Duration::from_secs(every);
                    while Instant::now() < next {
                        if gone() {
                            return Ok(None);
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    let said = post(
                        &format!("https://{host}/login/oauth/access_token"),
                        &[
                            ("client_id", self.app.clone()),
                            ("device_code", device.clone()),
                            (
                                "grant_type",
                                "urn:ietf:params:oauth:grant-type:device_code".into(),
                            ),
                        ],
                    )?;
                    match said["error"].as_str() {
                        Some("authorization_pending") if !late() => {}
                        Some("slow_down") if !late() => every += 5,
                        _ => return signed(&said, &host).map(Some),
                    }
                }
            }
            How::Back {
                listener,
                redirect,
                state,
                verifier,
            } => loop {
                if gone() {
                    return Ok(None);
                }
                if late() {
                    return Err("The browser did not come back".to_owned());
                }
                let Ok((stream, _)) = listener.accept() else {
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                };
                let code = match came_back(stream, state) {
                    None => continue,
                    Some(Err(why)) => return Err(why),
                    Some(Ok(code)) => code,
                };
                let said = post(
                    &format!("https://{host}/oauth/token"),
                    &[
                        ("client_id", self.app.clone()),
                        ("grant_type", "authorization_code".into()),
                        ("code", code),
                        ("redirect_uri", redirect.clone()),
                        ("code_verifier", verifier.clone()),
                    ],
                )?;
                return signed(&said, &host).map(Some);
            },
        }
    }
}

/// The token of `remote`'s host renewed when it ends soon (GitLab's, two hours long): asked before each use off the
/// window's thread. One refused is left as it is, and the host says so.
pub fn renew(remote: &WebRemote, host: &str) {
    static ONE: Mutex<()> = Mutex::new(());
    let due = || crate::tokens::renewal(host).filter(|(_, until)| *until < now() + EARLY);
    if due().is_none() {
        return;
    }
    let Ok(_one) = ONE.lock() else {
        return;
    };
    // Another thread, or the MCP process, may have renewed it meanwhile.
    let (Some((renew, _)), Some(app)) = (due(), app(remote)) else {
        return;
    };
    let said = post(
        &format!("{host}/oauth/token"),
        &[
            ("client_id", app),
            ("grant_type", "refresh_token".into()),
            ("refresh_token", renew),
        ],
    );
    if let Ok(signed) = said.and_then(|said| signed(&said, host)) {
        let _ = crate::tokens::save(host, &signed.token);
        if let Some(renew) = &signed.renew {
            let _ = crate::tokens::save_renewal(host, renew);
        }
    }
}

fn post(url: &str, form: &[(&str, String)]) -> Result<Value, String> {
    let request = http::Request::get(url)
        .method("POST")
        .header("Accept", "application/json")
        .form(form);
    let answer = http::send(&request).map_err(|e| e.to_string())?;
    serde_json::from_slice(&answer.body).map_err(|_| format!("It answered {}", answer.status))
}

/// The token an answer gives, or why it gives none.
fn signed(said: &Value, host: &str) -> Result<Signed, String> {
    let Some(token) = said["access_token"].as_str() else {
        return Err(why(said, host));
    };
    let renew = said["refresh_token"].as_str().map(|renew| {
        let lasts = said["expires_in"].as_u64().unwrap_or(7200);
        (renew.to_owned(), now() + lasts)
    });
    Ok(Signed {
        token: token.to_owned(),
        renew,
    })
}

fn why(said: &Value, host: &str) -> String {
    match said["error"].as_str() {
        Some("access_denied") => format!("Not allowed on {host}"),
        Some("expired_token" | "authorization_pending" | "slow_down") => {
            "The code was not entered in time".to_owned()
        }
        _ => (said["error_description"].as_str())
            .map_or_else(|| format!("{host} gave no token"), str::to_owned),
    }
}

/// What the browser brought: the code when it is this sign-in's (`state`), why not when it was refused, none for
/// anything else that asks (a page's icon).
fn came_back(mut stream: TcpStream, state: &str) -> Option<Result<String, String>> {
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let mut head = [0; 4096];
    let read = stream.read(&mut head).ok()?;
    let head = String::from_utf8_lossy(&head[..read]);
    let said = brought(head.lines().next()?, state);
    let (status, words) = match &said {
        Some(Ok(_)) => ("200 OK", "Signed in. You can go back to Artoo."),
        Some(Err(_)) => ("200 OK", "Not signed in. You can go back to Artoo."),
        None => ("404 Not Found", ""),
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{words}",
        words.len()
    );
    said
}

/// The code in a request's first line (`GET /?code=…&state=… HTTP/1.1`).
fn brought(line: &str, state: &str) -> Option<Result<String, String>> {
    let query = line.strip_prefix("GET /?")?.split(' ').next()?;
    let of = |key: &str| {
        query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v)
    };
    if of("state") != Some(state) {
        return None;
    }
    match of("code") {
        Some(code) => Some(Ok(code.to_owned())),
        None => Some(Err("Not allowed in the browser".to_owned())),
    }
}

fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// 32 bytes from the system's own source, as a URL takes them.
fn random() -> Result<String, String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|e| e.to_string())?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_sign_ins_answer_is_taken() {
        assert_eq!(
            brought("GET /?code=ab12&state=mine HTTP/1.1", "mine"),
            Some(Ok("ab12".to_owned()))
        );
        assert_eq!(
            brought("GET /?code=ab12&state=other HTTP/1.1", "mine"),
            None
        );
        assert_eq!(brought("GET /favicon.ico HTTP/1.1", "mine"), None);
        assert!(matches!(
            brought("GET /?error=access_denied&state=mine HTTP/1.1", "mine"),
            Some(Err(_))
        ));
    }

    #[test]
    fn the_challenge_is_the_verifiers_hash() {
        // RFC 7636, appendix B.
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn an_answer_gives_the_token_and_its_renewal_or_why_not() {
        let said =
            serde_json::json!({"access_token": "a", "refresh_token": "r", "expires_in": 7200});
        let signed_in = signed(&said, "gitlab.com").ok().unwrap();
        assert_eq!(signed_in.token, "a");
        assert_eq!(signed_in.renew.unwrap().0, "r");
        let said = serde_json::json!({"error": "access_denied"});
        assert_eq!(
            signed(&said, "github.com").err().as_deref(),
            Some("Not allowed on github.com")
        );
    }

    #[test]
    fn a_companys_gitlab_has_no_browser_way() {
        let remote = WebRemote {
            base: "https://gitlab.example.com/g/p".into(),
            github: false,
        };
        assert!(app(&remote).is_none());
    }
}
