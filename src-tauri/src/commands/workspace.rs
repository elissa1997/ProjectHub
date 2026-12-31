use std::collections::HashMap;
use std::path::{Path, PathBuf};

use chrono::Local;
use rusqlite::params;
use tauri::State;

use crate::db::{init_database, with_conn, DbState, BACKUPS_DIR_NAME, META_DIR_NAME};
use crate::error::{AppError, AppResult};
use crate::models::{SettingsMap, WorkspaceInfo};

fn get_workspace_root(db: &DbState) -> AppResult<PathBuf> {
    db.workspace_root
        .lock()
        .map_err(|_| AppError::InvalidArgument("工作目录锁状态异常".into()))?
        .clone()
        .ok_or(AppError::WorkspaceNotInitialized)
}

fn perform_backup(root: &Path, keep: usize) -> AppResult<PathBuf> {
    let backups_dir = root.join(META_DIR_NAME).join(BACKUPS_DIR_NAME);
    std::fs::create_dir_all(&backups_dir)?;

    let db_path = root.join(META_DIR_NAME).join("workspace.db");
    if !db_path.exists() {
        return Err(AppError::WorkspaceNotInitialized);
    }

    let stamp = Local::now().format("%Y%m%d_%H%M%S");
    let backup_path = backups_dir.join(format!("workspace_{stamp}.db"));
    std::fs::copy(&db_path, &backup_path)?;

    // Prune older snapshots keeping the newest `keep`.
    if keep > 0 {
        let mut entries: Vec<_> = std::fs::read_dir(&backups_dir)?
            .filter_map(|e| e.ok())
            .filter(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                name.starts_with("workspace_") && name.ends_with(".db")
            })
            .collect();
        entries.sort_by_key(|e| e.file_name());
        if entries.len() > keep {
            let remove_count = entries.len() - keep;
            for old in entries.into_iter().take(remove_count) {
                let _ = std::fs::remove_file(old.path());
            }
        }
    }

    Ok(backup_path)
}

#[tauri::command]
pub fn init_workspace(root: String, db: State<'_, DbState>) -> AppResult<WorkspaceInfo> {
    let root_path = PathBuf::from(&root);
    if !root_path.exists() {
        std::fs::create_dir_all(&root_path)?;
    }

    let (conn, db_path) = init_database(&root_path)?;

    let defaults = [
        ("workspace_root", root.as_str()),
        ("theme", "system"),
        ("drop_mode", "copy"),
        ("show_temp_files", "false"),
        ("backup_keep", "10"),
        (
            "module_folder_templates",
            r#"{"code":"01_code","reference":"02_reference","ui_design":"03_ui_design","feedback":"04_feedback","delivery":"05_delivery"}"#,
        ),
    ];

    for (key, value) in defaults {
        conn.execute(
            "INSERT OR IGNORE INTO settings (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
    }

    // Migrate unmodified legacy Chinese folder templates to English defaults.
    let legacy_templates = r#"{"code":"01_代码","reference":"02_参考文件","ui_design":"03_UI设计","feedback":"04_修改与反馈","delivery":"05_外发资料"}"#;
    let english_templates = r#"{"code":"01_code","reference":"02_reference","ui_design":"03_ui_design","feedback":"04_feedback","delivery":"05_delivery"}"#;
    conn.execute(
        "UPDATE settings SET value = ?1 WHERE key = 'module_folder_templates' AND value = ?2",
        params![english_templates, legacy_templates],
    )?;
    // Always keep workspace_root synced to current opened directory.
    conn.execute(
        "INSERT INTO settings (key, value) VALUES ('workspace_root', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![root],
    )?;

    let project_count: usize = conn
        .query_row("SELECT COUNT(*) FROM projects", [], |row| row.get(0))
        .unwrap_or(0);

    let keep: usize = conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'backup_keep'",
            [],
            |row| row.get::<_, String>(0),
        )
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10);

    // Run a lightweight auto-backup if the DB already has projects.
    if project_count > 0 {
        let _ = perform_backup(&root_path, keep);
    }

    {
        let mut conn_guard = db
            .conn
            .lock()
            .map_err(|_| AppError::InvalidArgument("数据库锁状态异常".into()))?;
        *conn_guard = Some(conn);
    }
    {
        let mut root_guard = db
            .workspace_root
            .lock()
            .map_err(|_| AppError::InvalidArgument("工作目录锁状态异常".into()))?;
        *root_guard = Some(root_path);
    }

    Ok(WorkspaceInfo {
        root,
        db_path: db_path.to_string_lossy().to_string(),
        project_count,
    })
}

#[tauri::command]
pub fn get_settings(db: State<'_, DbState>) -> AppResult<SettingsMap> {
    with_conn(&db, |conn| {
        let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
        let mut map = HashMap::new();
        let rows =
            stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?;
        for row in rows {
            let (k, v) = row?;
            map.insert(k, v);
        }
        Ok(map)
    })
}

#[tauri::command]
pub fn update_settings(patch: SettingsMap, db: State<'_, DbState>) -> AppResult<SettingsMap> {
    with_conn(&db, |conn| {
        for (key, value) in patch {
            conn.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )?;
        }
        Ok(())
    })?;
    get_settings(db)
}

#[tauri::command]
pub fn backup_workspace(db: State<'_, DbState>) -> AppResult<String> {
    let root = get_workspace_root(&db)?;
    let keep: usize = with_conn(&db, |conn| {
        let val = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'backup_keep'",
                [],
                |row| row.get::<_, String>(0),
            )
            .unwrap_or_else(|_| "10".into());
        Ok(val.parse().unwrap_or(10))
    })?;
    let path = perform_backup(&root, keep)?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn export_json(db: State<'_, DbState>) -> AppResult<String> {
    let root = get_workspace_root(&db)?;
    let json = with_conn(&db, |conn| {
        let mut settings = serde_json::Map::new();
        let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        for r in rows {
            let (k, v) = r?;
            settings.insert(k, serde_json::Value::String(v));
        }

        let mut projects = Vec::new();
        let mut pstmt = conn.prepare(
            "SELECT id, name, dir_name, project_type, status, description, tags, is_pinned, created_at, updated_at FROM projects",
        )?;
        let prows = pstmt.query_map([], |r| {
            let tags_raw: String = r.get(6)?;
            let tags: Vec<String> = serde_json::from_str(&tags_raw).unwrap_or_default();
            Ok(serde_json::json!({
                "id": r.get::<_, String>(0)?,
                "name": r.get::<_, String>(1)?,
                "dir_name": r.get::<_, String>(2)?,
                "project_type": r.get::<_, String>(3)?,
                "status": r.get::<_, String>(4)?,
                "description": r.get::<_, Option<String>>(5)?,
                "tags": tags,
                "is_pinned": r.get::<_, i32>(7)? != 0,
                "created_at": r.get::<_, String>(8)?,
                "updated_at": r.get::<_, String>(9)?,
            }))
        })?;
        for r in prows {
            projects.push(r?);
        }

        let mut tools = Vec::new();
        let mut tstmt = conn.prepare(
            "SELECT id, name, exe_path, args_template, kind, icon_key, show_in_toolbar, is_default, enabled, sort_order FROM external_tools",
        )?;
        let trows = tstmt.query_map([], |r| {
            Ok(serde_json::json!({
                "id": r.get::<_, String>(0)?,
                "name": r.get::<_, String>(1)?,
                "exe_path": r.get::<_, String>(2)?,
                "args_template": r.get::<_, String>(3)?,
                "kind": r.get::<_, String>(4)?,
                "icon_key": r.get::<_, Option<String>>(5)?,
                "show_in_toolbar": r.get::<_, i32>(6)? != 0,
                "is_default": r.get::<_, i32>(7)? != 0,
                "enabled": r.get::<_, i32>(8)? != 0,
                "sort_order": r.get::<_, i32>(9)?,
            }))
        })?;
        for r in trows {
            tools.push(r?);
        }

        let mut tasks = Vec::new();
        let mut task_stmt = conn.prepare(
            "SELECT id, project_id, title, description, status, priority, due_date, sort_order, created_at, updated_at FROM tasks",
        )?;
        let task_rows = task_stmt.query_map([], |r| {
            Ok(serde_json::json!({
                "id": r.get::<_, String>(0)?,
                "project_id": r.get::<_, String>(1)?,
                "title": r.get::<_, String>(2)?,
                "description": r.get::<_, Option<String>>(3)?,
                "status": r.get::<_, String>(4)?,
                "priority": r.get::<_, String>(5)?,
                "due_date": r.get::<_, Option<String>>(6)?,
                "sort_order": r.get::<_, f64>(7)?,
                "created_at": r.get::<_, String>(8)?,
                "updated_at": r.get::<_, String>(9)?,
            }))
        })?;
        for r in task_rows {
            tasks.push(r?);
        }

        Ok(serde_json::json!({
            "exported_at": Local::now().to_rfc3339(),
            "settings": settings,
            "external_tools": tools,
            "projects": projects,
            "tasks": tasks,
        }))
    })?;

    let backups_dir = root.join(META_DIR_NAME).join(BACKUPS_DIR_NAME);
    std::fs::create_dir_all(&backups_dir)?;
    let stamp = Local::now().format("%Y%m%d_%H%M%S");
    let out_path = backups_dir.join(format!("export_{stamp}.json"));
    std::fs::write(&out_path, serde_json::to_string_pretty(&json)?)?;
    Ok(out_path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn open_backup_dir(db: State<'_, DbState>) -> AppResult<()> {
    let root = get_workspace_root(&db)?;
    let backups_dir = root.join(META_DIR_NAME).join(BACKUPS_DIR_NAME);
    std::fs::create_dir_all(&backups_dir)?;
    crate::utils::hidden_command("explorer")
        .arg(&backups_dir)
        .spawn()?;
    Ok(())
}
