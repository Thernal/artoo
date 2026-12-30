//! Claude Code's hook that keeps a chat's watcher running (`crate::watch`): one `UserPromptSubmit` entry in a profile's
//! `settings.json`, added by Connect and taken out by Disconnect. Claude Code runs it in the background at every
//! message written in a chat (`asyncRewake`), says nothing of it, and wakes the chat when it ends with exit code 2 — so
//! no chat starts a watcher itself, or answers for one that ended.
//!
//! The file is its owner's, with hooks of other programs in it: only Artoo's own entry is touched, every other key
//! keeps its place and its value (`Json`), and a file that does not read as settings is left as it is.

use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::ser::{Serialize, SerializeMap, Serializer};
use serde_json::Value;
use std::path::{Path, PathBuf};

const EVENT: &str = "UserPromptSubmit";

/// What the watcher is run with; its entry is known by it.
const ARGS: [&str; 2] = ["agent-watch", "--hook"];

/// The seconds Claude Code lets it run: over the watcher's own limit, as one cut off here leaves its chat's record
/// behind, read as a chat at work.
const TIMEOUT: i64 = crate::watch::IDLE + 3600;

/// The first Claude Code whose changelog has the hook whole (`asyncRewake`; `args`, run without a shell, came before):
/// an older one would hold each message until the watcher ends.
const SINCE: (u32, u32, u32) = (2, 1, 287);

/// Whether a `claude` that says it is `version` ("2.1.351 (Claude Code)") runs the hook.
pub(crate) fn runs_on(version: &str) -> bool {
    let mut parts = version
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .split('.')
        .map(|n| n.parse::<u32>().ok());
    let mut next = || parts.next().flatten();
    match (next(), next(), next()) {
        (Some(a), Some(b), Some(c)) => (a, b, c) >= SINCE,
        _ => false,
    }
}

/// Puts the hook into `profile`, run as `exe`: once, an older entry of Artoo's replaced where it stands.
pub(crate) fn add(profile: &Path, exe: &str) -> Result<(), String> {
    change(profile, |settings| {
        let mut entry = Some(entry(exe));
        take_out(settings, &mut entry);
        let Some(entry) = entry else {
            return Ok(());
        };
        let groups = settings
            .at("hooks", Json::Map(Vec::new()))
            .and_then(|hooks| hooks.at(EVENT, Json::List(Vec::new())));
        let Some(Json::List(groups)) = groups else {
            return Err("its hooks are not as Claude Code writes them".to_owned());
        };
        groups.push(Json::Map(vec![(
            "hooks".to_owned(),
            Json::List(vec![entry]),
        )]));
        Ok(())
    })
}

/// Takes the hook out of `profile`, with the groups that held nothing else.
pub(crate) fn remove(profile: &Path) -> Result<(), String> {
    if !file(profile).exists() {
        return Ok(());
    }
    change(profile, |settings| {
        take_out(settings, &mut None);
        Ok(())
    })
}

/// Whether `profile` has the hook.
pub(crate) fn has(profile: &Path) -> bool {
    read(profile).is_some_and(|settings| {
        settings["hooks"][EVENT]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|group| group["hooks"].as_array())
            .flatten()
            .any(|entry| {
                let args = entry["args"].as_array().into_iter().flatten();
                is_ours(
                    entry["command"].as_str().unwrap_or_default(),
                    args.filter_map(Value::as_str),
                )
            })
    })
}

/// Whether `profile` has the hook and runs its hooks.
pub(crate) fn runs(profile: &Path) -> bool {
    has(profile) && read(profile).is_some_and(|s| s["disableAllHooks"] != Value::Bool(true))
}

fn file(profile: &Path) -> PathBuf {
    profile.join("settings.json")
}

fn read(profile: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(file(profile)).ok()?).ok()
}

/// Whether an entry is Artoo's watcher, wherever Artoo was when it was added.
fn is_ours<'a>(command: &'a str, args: impl Iterator<Item = &'a str>) -> bool {
    let whole: Vec<&str> = command.split_whitespace().chain(args).collect();
    whole.ends_with(&ARGS)
}

/// The entry as Claude Code reads it: the program run without a shell, so its path needs no quotes.
fn entry(exe: &str) -> Json {
    let text = |t: &str| Json::Leaf(Value::from(t));
    Json::Map(vec![
        ("type".to_owned(), text("command")),
        ("command".to_owned(), text(exe)),
        (
            "args".to_owned(),
            Json::List(ARGS.iter().map(|a| text(a)).collect()),
        ),
        ("asyncRewake".to_owned(), Json::Leaf(Value::from(true))),
        ("timeout".to_owned(), Json::Leaf(Value::from(TIMEOUT))),
    ])
}

/// Artoo's entries out of `settings`: the first under the event gives its place to `new` when there is one, the others
/// go with the groups and events they leave empty.
fn take_out(settings: &mut Json, new: &mut Option<Json>) {
    let Json::Map(all) = settings else {
        return;
    };
    let Some((_, Json::Map(events))) = all.iter_mut().find(|(k, _)| k == "hooks") else {
        return;
    };
    let mut emptied = false;
    events.retain_mut(|(event, groups)| {
        let Json::List(groups) = groups else {
            return true;
        };
        let mut left = false;
        groups.retain_mut(|group| {
            let Some(Json::List(entries)) = group.get_mut("hooks") else {
                return true;
            };
            let before = entries.len();
            entries.retain_mut(|entry| {
                if !entry.is_ours() {
                    return true;
                }
                match new.take_if(|_| event == EVENT) {
                    Some(new) => {
                        *entry = new;
                        true
                    }
                    None => false,
                }
            });
            let keep = !entries.is_empty() || before == 0;
            left |= !keep;
            keep
        });
        let keep = !(left && groups.is_empty());
        emptied |= !keep;
        keep
    });
    if emptied && events.is_empty() {
        all.retain(|(k, _)| k != "hooks");
    }
}

/// Whether Antigravity's hooks `file` has Artoo's (`crate::antigravity`): a key of its own there.
pub(crate) fn has_named(file: &Path) -> bool {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .is_some_and(|hooks| hooks["artoo"].is_object())
}

/// Artoo's key in Antigravity's hooks `file` made `hook`, where it stands, or taken out.
pub(crate) fn set_named(file: &Path, hook: Option<Value>) -> Result<(), String> {
    if hook.is_none() && !file.exists() {
        return Ok(());
    }
    let hook = hook
        .map(|h| serde_json::from_value::<Json>(h).map_err(|e| e.to_string()))
        .transpose()?;
    change_file(file, |hooks| {
        let Json::Map(all) = hooks else {
            return Err("its hooks are not as Antigravity writes them".to_owned());
        };
        match hook {
            None => all.retain(|(k, _)| k != "artoo"),
            Some(hook) => match all.iter_mut().find(|(k, _)| k == "artoo") {
                Some((_, old)) => *old = hook,
                None => all.push(("artoo".to_owned(), hook)),
            },
        }
        Ok(())
    })
}

/// `profile`'s settings changed by `f`, written only when that changed them.
fn change(profile: &Path, f: impl FnOnce(&mut Json) -> Result<(), String>) -> Result<(), String> {
    change_file(&file(profile), f)
}

/// The JSON of `file` changed by `f`.
fn change_file(file: &Path, f: impl FnOnce(&mut Json) -> Result<(), String>) -> Result<(), String> {
    let said = |why: String| format!("{}: {why}", file.display());
    // A link (settings kept elsewhere) stays one: what it points to is written.
    let target = file.canonicalize().unwrap_or_else(|_| file.to_owned());
    let text = match std::fs::read_to_string(&target) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(said(e.to_string())),
    };
    let mut settings = if text.trim().is_empty() {
        Json::Map(Vec::new())
    } else {
        serde_json::from_str(&text).map_err(|e| said(format!("left as it is, {e}")))?
    };
    let before = settings.clone();
    f(&mut settings).map_err(|why| said(format!("left as it is, {why}")))?;
    if settings == before {
        return Ok(());
    }
    let mut new = serde_json::to_string_pretty(&settings).map_err(|e| said(e.to_string()))?;
    if text.is_empty() || text.ends_with('\n') {
        new.push('\n');
    }
    // Beside it and renamed into place, with its permissions: a chat reading it never sees half a file.
    let beside = target.with_extension("json.artoo");
    let write = || {
        std::fs::write(&beside, &new)?;
        if let Ok(meta) = std::fs::metadata(&target) {
            std::fs::set_permissions(&beside, meta.permissions())?;
        }
        std::fs::rename(&beside, &target)
    };
    write().map_err(|e| {
        let _ = std::fs::remove_file(&beside);
        said(e.to_string())
    })
}

/// JSON with its keys in the order they were written, which `serde_json::Value` sorts.
#[derive(Clone, Debug, PartialEq)]
enum Json {
    Map(Vec<(String, Json)>),
    List(Vec<Json>),
    Leaf(Value),
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Map(all) => all.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn get_mut(&mut self, key: &str) -> Option<&mut Json> {
        match self {
            Json::Map(all) => all.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// The value of `key`, `or` put at the end when there is none; none of something that is no object.
    fn at(&mut self, key: &str, or: Json) -> Option<&mut Json> {
        if let Json::Map(all) = self
            && !all.iter().any(|(k, _)| k == key)
        {
            all.push((key.to_owned(), or));
        }
        self.get_mut(key)
    }

    fn text(&self) -> Option<&str> {
        match self {
            Json::Leaf(Value::String(s)) => Some(s),
            _ => None,
        }
    }

    fn is_ours(&self) -> bool {
        let args = match self.get("args") {
            Some(Json::List(args)) => args.as_slice(),
            _ => &[],
        };
        is_ours(
            self.get("command").and_then(Json::text).unwrap_or_default(),
            args.iter().filter_map(Json::text),
        )
    }
}

impl Serialize for Json {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self {
            Json::Map(all) => {
                let mut map = to.serialize_map(Some(all.len()))?;
                for (key, value) in all {
                    map.serialize_entry(key, value)?;
                }
                map.end()
            }
            Json::List(all) => to.collect_seq(all),
            Json::Leaf(value) => value.serialize(to),
        }
    }
}

impl<'de> Deserialize<'de> for Json {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Any;
        impl<'de> Visitor<'de> for Any {
            type Value = Json;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("JSON")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut from: A) -> Result<Json, A::Error> {
                let mut all = Vec::new();
                while let Some(one) = from.next_entry()? {
                    all.push(one);
                }
                Ok(Json::Map(all))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut from: A) -> Result<Json, A::Error> {
                let mut all = Vec::new();
                while let Some(one) = from.next_element()? {
                    all.push(one);
                }
                Ok(Json::List(all))
            }
            fn visit_str<E>(self, v: &str) -> Result<Json, E> {
                Ok(Json::Leaf(v.into()))
            }
            fn visit_bool<E>(self, v: bool) -> Result<Json, E> {
                Ok(Json::Leaf(v.into()))
            }
            fn visit_i64<E>(self, v: i64) -> Result<Json, E> {
                Ok(Json::Leaf(v.into()))
            }
            fn visit_u64<E>(self, v: u64) -> Result<Json, E> {
                Ok(Json::Leaf(v.into()))
            }
            fn visit_f64<E>(self, v: f64) -> Result<Json, E> {
                Ok(Json::Leaf(v.into()))
            }
            fn visit_unit<E>(self) -> Result<Json, E> {
                Ok(Json::Leaf(Value::Null))
            }
        }
        from.deserialize_any(Any)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A profile whose owner has settings and other programs' hooks, the event Artoo uses among them.
    const THEIRS: &str = r#"{
  "model": "opus",
  "env": {
    "B": "1",
    "A": "2"
  },
  "hooks": {
    "UserPromptSubmit": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "'/Users/a/.cargo/bin/otto' hook UserPromptSubmit",
            "timeout": 10
          }
        ]
      }
    ],
    "Stop": [
      {
        "matcher": "",
        "hooks": [
          {
            "type": "command",
            "command": "say \"done\" # ə",
            "timeout": 1.5
          }
        ]
      }
    ],
    "SessionStart": []
  },
  "alwaysThinkingEnabled": true
}
"#;

    fn profile(settings: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(file(dir.path()), settings).unwrap();
        dir
    }

    fn text(dir: &tempfile::TempDir) -> String {
        std::fs::read_to_string(file(dir.path())).unwrap()
    }

    #[test]
    fn it_is_added_once_beside_the_others_and_taken_out_alone() {
        let dir = profile(THEIRS);
        add(dir.path(), "/Applications/Artoo.app/Contents/MacOS/Artoo").unwrap();
        assert!(has(dir.path()) && runs(dir.path()));
        let settings = read(dir.path()).unwrap();
        let groups = settings["hooks"][EVENT].as_array().unwrap();
        assert_eq!(groups.len(), 2);
        assert_eq!(
            groups[1],
            serde_json::json!({"hooks": [{
                "type": "command",
                "command": "/Applications/Artoo.app/Contents/MacOS/Artoo",
                "args": ["agent-watch", "--hook"],
                "asyncRewake": true,
                "timeout": 5 * 3600,
            }]})
        );
        // Again: the file is not written.
        let once = text(&dir);
        add(dir.path(), "/Applications/Artoo.app/Contents/MacOS/Artoo").unwrap();
        assert_eq!(text(&dir), once);
        // Artoo moved: its one entry follows.
        add(dir.path(), "/opt/My Apps/Artoo").unwrap();
        assert_eq!(text(&dir).matches("agent-watch").count(), 1);
        assert!(text(&dir).contains("/opt/My Apps/Artoo"));
        // Out again: the owner's file, key for key as it was.
        remove(dir.path()).unwrap();
        assert_eq!(text(&dir), THEIRS);
        assert!(!has(dir.path()));
    }

    #[test]
    fn doubles_and_an_older_shape_of_it_leave_one() {
        let dir = profile(
            r#"{"hooks":{"UserPromptSubmit":[
                {"hooks":[{"type":"command","command":"'/old/Artoo' agent-watch --hook"},{"type":"command","command":"mine"}]},
                {"hooks":[{"type":"command","command":"/old/Artoo","args":["agent-watch","--hook"]}]}],
              "Stop":[{"hooks":[{"type":"command","command":"/old/Artoo","args":["agent-watch","--hook"]}]}]}}"#,
        );
        add(dir.path(), "/new/Artoo").unwrap();
        let settings = read(dir.path()).unwrap();
        assert_eq!(text(&dir).matches("agent-watch").count(), 1);
        let first = &settings["hooks"][EVENT][0]["hooks"];
        assert_eq!(first[0]["command"], "/new/Artoo");
        assert_eq!(first[1]["command"], "mine");
        assert!(settings["hooks"].get("Stop").is_none());
    }

    #[test]
    fn a_profile_without_settings_gets_them_and_keeps_none_of_it() {
        let dir = tempfile::tempdir().unwrap();
        remove(dir.path()).unwrap();
        assert!(!file(dir.path()).exists());
        add(dir.path(), "/x/Artoo").unwrap();
        assert!(has(dir.path()));
        remove(dir.path()).unwrap();
        assert_eq!(text(&dir), "{}\n");
    }

    #[test]
    fn settings_that_do_not_read_are_left_as_they_are() {
        for odd in ["{ // a comment\n}", r#"{"hooks": []}"#, "[]"] {
            let dir = profile(odd);
            assert!(
                add(dir.path(), "/x/Artoo")
                    .unwrap_err()
                    .contains("left as it is")
            );
            assert_eq!(text(&dir), odd);
        }
    }

    #[test]
    fn hooks_turned_off_do_not_run() {
        let dir = profile(r#"{"disableAllHooks":true}"#);
        add(dir.path(), "/x/Artoo").unwrap();
        assert!(has(dir.path()) && !runs(dir.path()));
    }

    #[test]
    fn a_claude_code_before_background_hooks_gets_none() {
        assert!(runs_on("2.1.351 (Claude Code)"));
        assert!(runs_on("2.1.287") && runs_on("3.0.0"));
        assert!(!runs_on("2.1.286 (Claude Code)") && !runs_on("1.9.400"));
        assert!(!runs_on("") && !runs_on("a build"));
    }
}
