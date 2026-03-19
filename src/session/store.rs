use std::path::PathBuf;

use serde::{Deserialize, Serialize};

const APP_NAME: &str = "nami";
const SESSION_FILE: &str = "session.json";

#[derive(Debug, Serialize, Deserialize)]
pub struct Session {
    pub left_dir: PathBuf,
    pub right_dir: PathBuf,
    #[serde(default = "default_width")]
    pub window_width: f32,
    #[serde(default = "default_height")]
    pub window_height: f32,
    #[serde(default)]
    pub left_tabs: Vec<PathBuf>,
    #[serde(default)]
    pub left_active_tab: usize,
    #[serde(default)]
    pub right_tabs: Vec<PathBuf>,
    #[serde(default)]
    pub right_active_tab: usize,
}

fn default_width() -> f32 { 1280.0 }
fn default_height() -> f32 { 800.0 }

impl Session {
    pub fn new(left_dir: PathBuf, right_dir: PathBuf) -> Self {
        Self {
            left_dir,
            right_dir,
            window_width: default_width(),
            window_height: default_height(),
            left_tabs: vec![],
            left_active_tab: 0,
            right_tabs: vec![],
            right_active_tab: 0,
        }
    }

    pub fn with_size(mut self, width: f32, height: f32) -> Self {
        self.window_width = width;
        self.window_height = height;
        self
    }
}

fn session_path() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join(APP_NAME).join(SESSION_FILE))
}

pub fn load() -> Option<Session> {
    let path = session_path()?;
    let data = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&data).ok()
}

pub fn save(session: &Session) {
    let Some(path) = session_path() else { return };

    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    if let Ok(json) = serde_json::to_string_pretty(session) {
        let _ = std::fs::write(path, json);
    }
}
