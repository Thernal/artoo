//! A scene is a named state of the app: the world it draws and how the snapshot reaches it (`ARTOO_SNAPSHOT_*`).
//! Its axes are the ways it varies — the theme, the window's size, its data —, and a run crosses them: every
//! combination is a case, one picture.

use crate::world::World;
use std::rc::Rc;

/// What the window opens on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Repo {
    /// The world's repository.
    Fixture,
    /// No repository: the welcome.
    None,
}

/// One picture: a scene with a value on each of its axes.
#[derive(Clone)]
pub struct Case {
    /// The scene's name and its values, as a file name: `requests/list--one-dark--wide--many`.
    pub id: String,
    pub scene: &'static str,
    pub about: &'static str,
    pub values: Vec<(&'static str, &'static str)>,
    pub world: World,
    pub repo: Repo,
    pub size: (u32, u32),
    pub theme: &'static str,
    /// `ARTOO_SNAPSHOT_VIEW`'s items.
    pub view: Vec<String>,
    pub env: Vec<(String, String)>,
    /// Files under the case's home, as the app keeps them (`Library/Application Support/Artoo/…`).
    pub home: Vec<(String, String)>,
    /// The plugin it needs loaded: `tasks` or `terminal`.
    pub plugin: Option<&'static str>,
    /// The branch checked out instead of `main`.
    pub checkout: Option<&'static str>,
    /// Folders copied into the case's own folder before it runs: from (relative to this repository), to (its name
    /// there, `{work}/<name>` in a knob). A plugin's fixture written to by the plugin stays the case's.
    pub copies: Vec<(&'static str, &'static str)>,
    /// Files written in the case's own folder after the copies, over what they brought.
    pub files: Vec<(String, String)>,
}

impl Case {
    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        self.env.retain(|(k, _)| k != key);
        self.env.push((key.to_owned(), value.into()));
    }

    pub fn view(&mut self, item: impl Into<String>) {
        self.view.push(item.into());
    }

    /// A file of the app's data folder.
    pub fn data(&mut self, name: &str, body: impl Into<String>) {
        self.home.push((
            format!("Library/Application Support/Artoo/{name}"),
            body.into(),
        ));
    }
}

pub type Apply = Rc<dyn Fn(&mut Case)>;

pub struct Axis {
    pub name: &'static str,
    /// Its values, the first the one a quick run takes when the axis is everywhere's.
    pub values: Vec<(&'static str, Apply)>,
}

impl Axis {
    pub fn new(name: &'static str) -> Axis {
        Axis {
            name,
            values: Vec::new(),
        }
    }

    pub fn value(mut self, name: &'static str, apply: impl Fn(&mut Case) + 'static) -> Axis {
        self.values.push((name, Rc::new(apply)));
        self
    }
}

pub struct Scene {
    pub name: &'static str,
    pub about: &'static str,
    pub setup: Apply,
    /// Its own axes: every value of each is drawn in every run.
    pub axes: Vec<Axis>,
}

impl Scene {
    pub fn new(
        name: &'static str,
        about: &'static str,
        setup: impl Fn(&mut Case) + 'static,
    ) -> Scene {
        Scene {
            name,
            about,
            setup: Rc::new(setup),
            axes: Vec::new(),
        }
    }

    pub fn cross(mut self, axis: Axis) -> Scene {
        self.axes.push(axis);
        self
    }
}

/// How much of the axes every scene shares (theme, size) a run crosses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Breadth {
    /// The first theme and size.
    Quick,
    /// Two themes (dark, light) by two sizes (wide, narrow).
    Cross,
    /// Every theme by every size.
    All,
}

pub const THEMES: [&str; 6] = [
    "one-dark",
    "paper",
    "colour-blind",
    "night",
    "graphite",
    "darcula",
];

/// A window size by its name: `wide`, 1480 × 920.
pub type Size = (&'static str, (u32, u32));

pub const SIZES: [Size; 4] = [
    ("wide", (1480, 920)),
    ("narrow", (1000, 720)),
    ("laptop", (1280, 800)),
    ("small", (760, 600)),
];

/// Every case of `scenes` a run of `breadth` draws, those whose scene holds one of `only`'s words (any, when none).
pub fn expand(scenes: &[Scene], breadth: Breadth, only: &[String]) -> Vec<Case> {
    let (themes, sizes): (&[&str], &[Size]) = match breadth {
        Breadth::Quick => (&THEMES[..1], &SIZES[..1]),
        Breadth::Cross => (&THEMES[..2], &SIZES[..2]),
        Breadth::All => (&THEMES, &SIZES),
    };
    let mut out = Vec::new();
    for scene in scenes {
        if !only.is_empty() && !only.iter().any(|w| scene.name.contains(w.as_str())) {
            continue;
        }
        // Its own axes crossed: each combination a list of (axis, value, apply).
        let mut combos: Vec<Vec<(&'static str, &'static str, Apply)>> = vec![Vec::new()];
        for axis in &scene.axes {
            let mut next = Vec::new();
            for combo in &combos {
                for (value, apply) in &axis.values {
                    let mut c = combo.clone();
                    c.push((axis.name, *value, apply.clone()));
                    next.push(c);
                }
            }
            combos = next;
        }
        for theme in themes {
            for (size_name, size) in sizes {
                for combo in &combos {
                    let mut case = Case {
                        id: String::new(),
                        scene: scene.name,
                        about: scene.about,
                        values: vec![("theme", *theme), ("size", *size_name)],
                        world: World::typical(),
                        repo: Repo::Fixture,
                        size: *size,
                        theme,
                        view: Vec::new(),
                        env: Vec::new(),
                        home: Vec::new(),
                        plugin: None,
                        checkout: None,
                        copies: Vec::new(),
                        files: Vec::new(),
                    };
                    (scene.setup)(&mut case);
                    for (axis, value, apply) in combo {
                        case.values.push((axis, value));
                        apply(&mut case);
                    }
                    let values: Vec<&str> = case.values.iter().map(|(_, v)| *v).collect();
                    // A file name on every system: a value's `:` (`plugins:installed`) as `-`.
                    case.id = format!("{}--{}", scene.name, values.join("--")).replace(':', "-");
                    out.push(case);
                }
            }
        }
    }
    out
}
