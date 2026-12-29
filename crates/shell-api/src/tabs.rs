//! The window's tabs' contract (Design flow 02, #49): what the project heading the menu knows of each tab. A tab is a
//! project open in the window.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

/// What a window's tabs need to know about each tab.
#[derive(Clone)]
pub struct TabInfo {
    /// The tab's id (its entity's): what a row of another project's names it by.
    pub id: u64,
    pub title: String,
    pub news: bool,
    pub active: bool,
    /// The repository, for Reveal in Finder and a new window.
    pub root: Option<PathBuf>,
    /// Its unread notifications.
    pub unread: usize,
    /// The host its repository is kept on (`gitlab.example.com`): the projects' menu says it under the name.
    pub host: Option<String>,
}

pub type TabModel = Rc<RefCell<Vec<TabInfo>>>;
