//! Theme plugins (#275, `artoo_plugin_api::theme`): a folder of `plugin.json`, its stamp, and `themes/*.json`. Nothing
//! of it is loaded or run: its themes are handed to the theme as Artoo starts, listed under its name.

use artoo_plugin_api::theme::{FOLDER, MANIFEST, MOST_BYTES, MOST_THEMES};
use artoo_plugin_api::{ABI, SDK, Stamp};
use serde::Deserialize;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct Manifest {
    id: String,
    name: String,
    version: String,
    #[serde(default)]
    repository: String,
}

/// Whether `dir` is a theme plugin's folder: its stamp and its themes' folder.
pub(crate) fn is_one(dir: &Path) -> bool {
    dir.join(MANIFEST).is_file() && dir.join(FOLDER).is_dir()
}

/// Its stamp, as `plugin.json` says it: a theme plugin provides and requires nothing, and is built for no SDK.
pub(crate) fn stamp_of(dir: &Path) -> Result<Stamp, String> {
    let text = std::fs::read_to_string(dir.join(MANIFEST))
        .map_err(|e| format!("its {MANIFEST} cannot be read: {e}"))?;
    stamp_in(&text)
}

fn stamp_in(text: &str) -> Result<Stamp, String> {
    let m: Manifest =
        serde_json::from_str(text).map_err(|e| format!("its {MANIFEST} is not one: {e}"))?;
    if !crate::market::valid_id(&m.id) {
        return Err(format!("its id “{}” cannot name a folder", m.id));
    }
    Ok(Stamp {
        abi: ABI.to_owned(),
        sdk: SDK.to_owned(),
        id: m.id,
        name: m.name,
        version: m.version,
        repository: m.repository,
        provides: Vec::new(),
        requires: Vec::new(),
    })
}

/// Its themes' files, by name: the first `MOST_THEMES`.
fn files(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = (std::fs::read_dir(dir.join(FOLDER))
        .into_iter()
        .flatten()
        .flatten())
    .map(|e| e.path())
    .filter(|p| p.is_file() && p.extension().is_some_and(|e| e == "json"))
    .collect();
    found.sort();
    found.truncate(MOST_THEMES);
    found
}

/// Its themes, each file's text: one larger than `MOST_BYTES` is left out.
pub(crate) fn texts(dir: &Path) -> Vec<String> {
    (files(dir).iter())
        .filter(|f| std::fs::metadata(f).is_ok_and(|m| m.len() <= MOST_BYTES))
        .filter_map(|f| std::fs::read_to_string(f).ok())
        .collect()
}

/// Whether a downloaded zip is a theme plugin's: its stamp at its top.
pub(crate) fn in_zip(zip: &Path) -> bool {
    let Ok(file) = std::fs::File::open(zip) else {
        return false;
    };
    zip::ZipArchive::new(file).is_ok_and(|mut a| a.by_name(MANIFEST).is_ok())
}

/// A theme plugin's zip out into `dir`: its stamp and its themes, nothing else; each theme a JSON object. Its stamp.
pub(crate) fn unpack(zip: &Path, dir: &Path) -> Result<Stamp, String> {
    let file = std::fs::File::open(zip).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("not a zip: {e}"))?;
    std::fs::create_dir_all(dir.join(FOLDER)).map_err(|e| e.to_string())?;
    let (mut stamp, mut themes) = (None, 0);
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        // By its name alone: a path in an archive decides nothing about where it lands.
        let Some(name) = entry.enclosed_name() else {
            continue;
        };
        let parts: Vec<_> = name
            .components()
            .map(|c| c.as_os_str().to_owned())
            .collect();
        let manifest = parts.len() == 1 && parts[0] == MANIFEST;
        let theme = parts.len() == 2
            && parts[0] == FOLDER
            && name.extension().is_some_and(|e| e == "json")
            && themes < MOST_THEMES;
        if !entry.is_file() || !(manifest || theme) {
            continue;
        }
        let mut text = String::new();
        (&mut entry)
            .take(MOST_BYTES + 1)
            .read_to_string(&mut text)
            .map_err(|e| format!("{} cannot be read: {e}", name.display()))?;
        if text.len() as u64 > MOST_BYTES {
            return Err(format!(
                "{} is larger than a theme file may be",
                name.display()
            ));
        }
        if manifest {
            stamp = Some(stamp_in(&text)?);
        } else if serde_json::from_str::<serde_json::Value>(&text).is_ok_and(|v| v.is_object()) {
            themes += 1;
        } else {
            return Err(format!("{} is not a theme file", name.display()));
        }
        std::fs::write(dir.join(&name), text).map_err(|e| e.to_string())?;
    }
    if themes == 0 {
        return Err("it holds no theme".to_owned());
    }
    stamp.ok_or_else(|| format!("it holds no {MANIFEST}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zip_of(path: &Path, entries: &[(&str, &[u8])]) {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (name, bytes) in entries {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            std::io::Write::write_all(&mut zip, bytes).unwrap();
        }
        zip.finish().unwrap();
    }

    const STAMP: &[u8] =
        br#"{"id": "nord", "name": "Nord", "version": "1.2.0", "repository": "https://github.com/a/artoo-nord"}"#;

    #[test]
    fn a_theme_plugins_zip_gives_its_stamp_and_its_themes_and_nothing_else() {
        let dir = std::env::temp_dir().join(format!("artoo-theme-plugin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let zip = dir.join("nord-theme.zip");
        zip_of(
            &zip,
            &[
                ("plugin.json", STAMP),
                (
                    "themes/nord.json",
                    br#"{"name": "Nord", "extends": "linear-dark"}"#,
                ),
                ("themes/../../escape.json", b"{}"),
                ("README.md", b"# Nord"),
            ],
        );
        assert!(in_zip(&zip));
        let out = dir.join("nord");
        let stamp = unpack(&zip, &out).unwrap();
        assert_eq!(
            (
                stamp.id.as_str(),
                stamp.name.as_str(),
                stamp.version.as_str()
            ),
            ("nord", "Nord", "1.2.0")
        );
        assert!(stamp.provides.is_empty() && stamp.requires.is_empty());
        assert!(is_one(&out));
        assert_eq!(stamp_of(&out).unwrap(), stamp);
        assert_eq!(texts(&out).len(), 1);
        assert!(!out.join("README.md").exists() && !dir.join("escape.json").exists());

        // No stamp, a theme that is no JSON object, no theme: refused, saying why.
        zip_of(&zip, &[("themes/nord.json", b"{}")]);
        assert!(!in_zip(&zip));
        assert_eq!(
            unpack(&zip, &dir.join("a")).unwrap_err(),
            "it holds no plugin.json"
        );
        zip_of(
            &zip,
            &[("plugin.json", STAMP), ("themes/nord.json", b"[1]")],
        );
        assert!(
            unpack(&zip, &dir.join("b"))
                .unwrap_err()
                .contains("is not a theme file")
        );
        zip_of(&zip, &[("plugin.json", STAMP)]);
        assert_eq!(
            unpack(&zip, &dir.join("c")).unwrap_err(),
            "it holds no theme"
        );
        zip_of(
            &zip,
            &[
                (
                    "plugin.json",
                    br#"{"id": "../x", "name": "X", "version": "1"}"#,
                ),
                ("themes/x.json", b"{}"),
            ],
        );
        assert!(
            unpack(&zip, &dir.join("d"))
                .unwrap_err()
                .contains("cannot name a folder")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
