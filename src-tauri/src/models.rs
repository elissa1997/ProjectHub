use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceInfo {
    pub root: String,
    pub db_path: String,
    pub project_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalTool {
    pub id: String,
    pub name: String,
    pub exe_path: String,
    pub args_template: String,
    pub kind: String, // "editor" | "vcs_gui" | "general"
    pub icon_key: Option<String>,
    pub show_in_toolbar: bool,
    pub is_default: bool,
    pub enabled: bool,
    #[serde(default)]
    pub run_as_admin: bool,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectModule {
    pub project_id: String,
    pub module_key: String, // "code" | "reference" | "ui_design" | "feedback" | "delivery" | "tasks"
    pub enabled: bool,
    pub folder_name: Option<String>,
    pub sort_order: i32,
}

fn default_code_scan_mode() -> String {
    "auto".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub dir_name: String,
    pub project_type: String, // "software" | "general"
    pub status: String,       // "active" | "paused" | "archived"
    pub description: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_code_scan_mode")]
    pub code_scan_mode: String, // "auto" | "root" | "multi"
    pub is_pinned: bool,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub modules: Vec<ProjectModule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectFilter {
    pub search: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateProjectPayload {
    pub name: String,
    pub dir_name: String,
    pub project_type: String,
    pub description: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub enabled_modules: Vec<String>,
    pub init_git: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodeRepo {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub rel_path: String,
    pub vcs_type: String, // "git" | "svn" | "none" (currently active VCS)
    #[serde(default)]
    pub has_git: bool,
    #[serde(default)]
    pub has_svn: bool,
    pub preferred_tool_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileNoteItem {
    pub project_id: String,
    pub module_key: String,
    pub rel_path: String,
    pub note: String,
    pub tag: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalSearchResult {
    pub kind: String, // "project" | "task" | "note" | "file"
    pub project_id: String,
    pub project_name: String,
    pub module_key: Option<String>,
    pub rel_path: Option<String>,
    pub title: String,
    pub subtitle: Option<String>,
    pub tag: Option<String>,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleEntryCheck {
    pub exists: bool,
    pub is_dir: bool,
    pub abs_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub rel_path: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified_at: Option<String>,
    pub extension: Option<String>,
    pub note: Option<String>,
    pub tag: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskItem {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub description: Option<String>,
    pub status: String,   // "todo" | "in_progress" | "review" | "done"
    pub priority: String, // "low" | "medium" | "high"
    pub due_date: Option<String>,
    pub linked_module: Option<String>,
    pub linked_rel_path: Option<String>,
    pub sort_order: f64,
    pub created_at: String,
    pub updated_at: String,
}

pub type SettingsMap = HashMap<String, String>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FsChangedPayload {
    pub project_id: String,
    pub paths: Vec<String>,
}
