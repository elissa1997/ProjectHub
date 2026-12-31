use std::collections::HashMap;
use std::path::PathBuf;

use chrono::Utc;
use rusqlite::{params, Connection};
use tauri::State;
use uuid::Uuid;

use crate::db::{with_conn, DbState};
use crate::error::{AppError, AppResult};
use crate::models::{CreateProjectPayload, Project, ProjectFilter, ProjectModule};
use crate::utils::{default_folder_templates, hidden_command, validate_english_dir_name};

const ALL_MODULE_KEYS: [&str; 6] = [
    "code",
    "reference",
    "ui_design",
    "feedback",
    "delivery",
    "tasks",
];

fn load_folder_templates(conn: &Connection) -> HashMap<String, String> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'module_folder_templates'",
            [],
            |row| row.get(0),
        )
        .ok();
    if let Some(json_str) = raw {
        if let Ok(parsed) = serde_json::from_str::<HashMap<String, String>>(&json_str) {
            let mut defaults = default_folder_templates();
            for (k, v) in parsed {
                if !v.trim().is_empty() {
                    defaults.insert(k, v.trim().to_string());
                }
            }
            return defaults;
        }
    }
    default_folder_templates()
}

fn load_project_modules(conn: &Connection, project_id: &str) -> AppResult<Vec<ProjectModule>> {
    let mut stmt = conn.prepare(
        "SELECT project_id, module_key, enabled, folder_name, sort_order
         FROM project_modules
         WHERE project_id = ?1
         ORDER BY sort_order ASC",
    )?;
    let rows = stmt.query_map([project_id], |row| {
        Ok(ProjectModule {
            project_id: row.get(0)?,
            module_key: row.get(1)?,
            enabled: row.get::<_, i32>(2)? != 0,
            folder_name: row.get(3)?,
            sort_order: row.get(4)?,
        })
    })?;
    let mut list = Vec::new();
    for row in rows {
        list.push(row?);
    }
    Ok(list)
}

fn parse_tags(raw: &str) -> Vec<String> {
    serde_json::from_str::<Vec<String>>(raw).unwrap_or_default()
}

fn normalize_tags(tags: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for raw in tags {
        let t = raw.trim();
        if t.is_empty() {
            continue;
        }
        if !out.iter().any(|e: &String| e.eq_ignore_ascii_case(t)) {
            out.push(t.to_string());
        }
    }
    out
}

fn load_project_by_id(conn: &Connection, id: &str) -> AppResult<Project> {
    let mut project = conn.query_row(
        "SELECT id, name, dir_name, project_type, status, description, tags,
                COALESCE(code_scan_mode, 'auto'), is_pinned, created_at, updated_at
         FROM projects WHERE id = ?1",
        [id],
        |row| {
            let tags_raw: String = row.get(6)?;
            Ok(Project {
                id: row.get(0)?,
                name: row.get(1)?,
                dir_name: row.get(2)?,
                project_type: row.get(3)?,
                status: row.get(4)?,
                description: row.get(5)?,
                tags: parse_tags(&tags_raw),
                code_scan_mode: row.get(7)?,
                is_pinned: row.get::<_, i32>(8)? != 0,
                created_at: row.get(9)?,
                updated_at: row.get(10)?,
                modules: Vec::new(),
            })
        },
    )?;
    project.modules = load_project_modules(conn, id)?;
    Ok(project)
}

fn get_workspace_root(db: &DbState) -> AppResult<PathBuf> {
    db.workspace_root
        .lock()
        .map_err(|_| AppError::InvalidArgument("工作目录锁状态异常".into()))?
        .clone()
        .ok_or(AppError::WorkspaceNotInitialized)
}

#[tauri::command]
pub fn list_projects(
    filter: Option<ProjectFilter>,
    db: State<'_, DbState>,
) -> AppResult<Vec<Project>> {
    with_conn(&db, |conn| {
        let mut stmt = conn.prepare(
            "SELECT id, name, dir_name, project_type, status, description, tags,
                    COALESCE(code_scan_mode, 'auto'), is_pinned, created_at, updated_at
             FROM projects
             ORDER BY is_pinned DESC, updated_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            let tags_raw: String = row.get(6)?;
            Ok(Project {
                id: row.get(0)?,
                name: row.get(1)?,
                dir_name: row.get(2)?,
                project_type: row.get(3)?,
                status: row.get(4)?,
                description: row.get(5)?,
                tags: parse_tags(&tags_raw),
                code_scan_mode: row.get(7)?,
                is_pinned: row.get::<_, i32>(8)? != 0,
                created_at: row.get(9)?,
                updated_at: row.get(10)?,
                modules: Vec::new(),
            })
        })?;

        let search_q = filter
            .as_ref()
            .and_then(|f| f.search.as_ref())
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty());
        let status_f = filter
            .as_ref()
            .and_then(|f| f.status.as_ref())
            .filter(|s| !s.is_empty() && s.as_str() != "all");

        let mut projects = Vec::new();
        for row in rows {
            let mut p = row?;
            if let Some(st) = status_f {
                if &p.status != st {
                    continue;
                }
            }
            if let Some(ref q) = search_q {
                let in_name = p.name.to_lowercase().contains(q);
                let in_desc = p
                    .description
                    .as_ref()
                    .map(|d| d.to_lowercase().contains(q))
                    .unwrap_or(false);
                let in_tags = p.tags.iter().any(|t| t.to_lowercase().contains(q));
                if !in_name && !in_desc && !in_tags {
                    continue;
                }
            }
            p.modules = load_project_modules(conn, &p.id)?;
            projects.push(p);
        }
        Ok(projects)
    })
}

#[tauri::command]
pub fn create_project(
    payload: CreateProjectPayload,
    db: State<'_, DbState>,
) -> AppResult<Project> {
    let display_name = payload.name.trim().to_string();
    if display_name.is_empty() {
        return Err(AppError::InvalidArgument("项目名称不能为空".into()));
    }
    let dir_name = validate_english_dir_name(&payload.dir_name)?;
    let root = get_workspace_root(&db)?;
    let project_dir = root.join(&dir_name);

    if project_dir.exists() {
        return Err(AppError::InvalidArgument(format!(
            "工作目录下已存在同名文件夹: {dir_name}"
        )));
    }

    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();

    let created = with_conn(&db, |conn| {
        let dup: i64 = conn.query_row(
            "SELECT COUNT(*) FROM projects WHERE dir_name = ?1",
            [&dir_name],
            |row| row.get(0),
        )?;
        if dup > 0 {
            return Err(AppError::InvalidArgument(format!(
                "已存在同名项目目录: {dir_name}"
            )));
        }

        let templates = load_folder_templates(conn);
        std::fs::create_dir_all(&project_dir)?;
        let tags_json = serde_json::to_string(&normalize_tags(payload.tags))?;

        conn.execute(
            "INSERT INTO projects (
                id, name, dir_name, project_type, status, description, tags,
                is_pinned, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, 'active', ?5, ?6, 0, ?7, ?8)",
            params![
                id,
                display_name,
                dir_name,
                payload.project_type,
                payload.description.as_deref().filter(|s| !s.trim().is_empty()),
                tags_json,
                now,
                now
            ],
        )?;

        for (idx, key) in ALL_MODULE_KEYS.iter().enumerate() {
            let enabled = payload.enabled_modules.iter().any(|k| k == key);
            let folder_name = if *key == "tasks" {
                None
            } else {
                Some(
                    templates
                        .get(*key)
                        .cloned()
                        .unwrap_or_else(|| (*key).to_string()),
                )
            };

            if enabled {
                if let Some(ref fname) = folder_name {
                    let module_dir = project_dir.join(fname);
                    std::fs::create_dir_all(&module_dir)?;

                    if *key == "code" && payload.init_git {
                        let _ = hidden_command("git")
                            .args(["init"])
                            .current_dir(&module_dir)
                            .output();
                    }
                }
            }

            conn.execute(
                "INSERT INTO project_modules (project_id, module_key, enabled, folder_name, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, key, if enabled { 1 } else { 0 }, folder_name, idx as i32],
            )?;
        }

        load_project_by_id(conn, &id)
    })?;

    Ok(created)
}

#[tauri::command]
pub fn update_project(
    id: String,
    patch: serde_json::Value,
    db: State<'_, DbState>,
) -> AppResult<Project> {
    let root = get_workspace_root(&db)?;
    let now = Utc::now().to_rfc3339();

    with_conn(&db, |conn| {
        let current = load_project_by_id(conn, &id)?;
        let new_name = patch
            .get("name")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or(current.name.clone());

        let mut new_dir_name = current.dir_name.clone();
        if let Some(requested_dir) = patch.get("dir_name").and_then(|v| v.as_str()) {
            let trimmed = requested_dir.trim();
            if !trimmed.is_empty() && trimmed != current.dir_name {
                let candidate = validate_english_dir_name(trimmed)?;
                let old_path = root.join(&current.dir_name);
                let new_path = root.join(&candidate);
                if new_path.exists() {
                    return Err(AppError::InvalidArgument(format!(
                        "目标目录已存在: {candidate}"
                    )));
                }
                if old_path.exists() {
                    std::fs::rename(&old_path, &new_path)?;
                }
                new_dir_name = candidate;
            }
        }

        let new_desc = match patch.get("description") {
            Some(serde_json::Value::String(s)) => {
                let t = s.trim();
                if t.is_empty() {
                    None
                } else {
                    Some(t.to_string())
                }
            }
            Some(serde_json::Value::Null) => None,
            _ => current.description.clone(),
        };

        let new_status = patch
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or(&current.status)
            .to_string();

        let new_pinned = patch
            .get("is_pinned")
            .and_then(|v| v.as_bool())
            .unwrap_or(current.is_pinned);

        let new_type = patch
            .get("project_type")
            .and_then(|v| v.as_str())
            .unwrap_or(&current.project_type)
            .to_string();

        let new_tags = match patch.get("tags") {
            Some(serde_json::Value::Array(arr)) => normalize_tags(
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect(),
            ),
            _ => current.tags.clone(),
        };
        let tags_json = serde_json::to_string(&new_tags)?;
        let new_code_scan_mode = match patch.get("code_scan_mode").and_then(|v| v.as_str()) {
            Some(m) if matches!(m, "auto" | "root" | "multi") => m.to_string(),
            Some(_) => {
                return Err(AppError::InvalidArgument(
                    "code_scan_mode 仅支持 auto / root / multi".into(),
                ))
            }
            None => current.code_scan_mode.clone(),
        };

        conn.execute(
            "UPDATE projects
             SET name = ?1, dir_name = ?2, project_type = ?3, status = ?4,
                 description = ?5, tags = ?6, code_scan_mode = ?7, is_pinned = ?8, updated_at = ?9
             WHERE id = ?10",
            params![
                new_name,
                new_dir_name,
                new_type,
                new_status,
                new_desc,
                tags_json,
                new_code_scan_mode,
                if new_pinned { 1 } else { 0 },
                now,
                id
            ],
        )?;

        load_project_by_id(conn, &id)
    })
}

#[tauri::command]
pub fn update_project_modules(
    id: String,
    modules: Vec<ProjectModule>,
    db: State<'_, DbState>,
) -> AppResult<Vec<ProjectModule>> {
    let root = get_workspace_root(&db)?;
    let now = Utc::now().to_rfc3339();

    with_conn(&db, |conn| {
        let project = load_project_by_id(conn, &id)?;
        let project_dir = root.join(&project.dir_name);
        let templates = load_folder_templates(conn);

        for m in &modules {
            let folder_name = if m.module_key == "tasks" {
                None
            } else {
                m.folder_name
                    .clone()
                    .or_else(|| templates.get(&m.module_key).cloned())
            };

            // Turning ON creates missing folder; turning OFF NEVER deletes disk data!
            if m.enabled {
                if let Some(ref fname) = folder_name {
                    let mod_dir = project_dir.join(fname);
                    if !mod_dir.exists() {
                        std::fs::create_dir_all(&mod_dir)?;
                    }
                }
            }

            conn.execute(
                "INSERT INTO project_modules (project_id, module_key, enabled, folder_name, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(project_id, module_key) DO UPDATE SET
                    enabled = excluded.enabled,
                    folder_name = COALESCE(project_modules.folder_name, excluded.folder_name),
                    sort_order = excluded.sort_order",
                params![id, m.module_key, if m.enabled { 1 } else { 0 }, folder_name, m.sort_order],
            )?;
        }

        conn.execute(
            "UPDATE projects SET updated_at = ?1 WHERE id = ?2",
            params![now, id],
        )?;

        load_project_modules(conn, &id)
    })
}

#[tauri::command]
pub fn delete_project(
    id: String,
    delete_files: bool,
    db: State<'_, DbState>,
) -> AppResult<()> {
    let root = get_workspace_root(&db)?;

    let dir_name: Option<String> = with_conn(&db, |conn| {
        let dir: Option<String> = conn
            .query_row("SELECT dir_name FROM projects WHERE id = ?1", [&id], |row| {
                row.get(0)
            })
            .ok();
        conn.execute("DELETE FROM projects WHERE id = ?1", [&id])?;
        Ok(dir)
    })?;

    if delete_files {
        if let Some(name) = dir_name {
            let project_dir = root.join(name);
            if project_dir.exists() {
                trash::delete(&project_dir)
                    .map_err(|e| AppError::InvalidArgument(format!("移至回收站失败: {e}")))?;
            }
        }
    }
    Ok(())
}
