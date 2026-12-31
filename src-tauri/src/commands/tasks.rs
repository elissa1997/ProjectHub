use chrono::Utc;
use rusqlite::params;
use tauri::State;
use uuid::Uuid;

use crate::db::{with_conn, DbState};
use crate::error::{AppError, AppResult};
use crate::models::TaskItem;

fn load_task(conn: &rusqlite::Connection, id: &str) -> AppResult<TaskItem> {
    conn.query_row(
        "SELECT id, project_id, title, description, status, priority,
                due_date, linked_module, linked_rel_path, sort_order,
                created_at, updated_at
         FROM tasks WHERE id = ?1",
        [id],
        |row| {
            Ok(TaskItem {
                id: row.get(0)?,
                project_id: row.get(1)?,
                title: row.get(2)?,
                description: row.get(3)?,
                status: row.get(4)?,
                priority: row.get(5)?,
                due_date: row.get(6)?,
                linked_module: row.get(7)?,
                linked_rel_path: row.get(8)?,
                sort_order: row.get(9)?,
                created_at: row.get(10)?,
                updated_at: row.get(11)?,
            })
        },
    )
    .map_err(AppError::from)
}

#[tauri::command]
pub fn list_tasks(project_id: String, db: State<'_, DbState>) -> AppResult<Vec<TaskItem>> {
    with_conn(&db, |conn| {
        let mut stmt = conn.prepare(
            "SELECT id, project_id, title, description, status, priority,
                    due_date, linked_module, linked_rel_path, sort_order,
                    created_at, updated_at
             FROM tasks
             WHERE project_id = ?1
             ORDER BY sort_order ASC, created_at ASC",
        )?;
        let rows = stmt.query_map([project_id], |row| {
            Ok(TaskItem {
                id: row.get(0)?,
                project_id: row.get(1)?,
                title: row.get(2)?,
                description: row.get(3)?,
                status: row.get(4)?,
                priority: row.get(5)?,
                due_date: row.get(6)?,
                linked_module: row.get(7)?,
                linked_rel_path: row.get(8)?,
                sort_order: row.get(9)?,
                created_at: row.get(10)?,
                updated_at: row.get(11)?,
            })
        })?;
        let mut list = Vec::new();
        for row in rows {
            list.push(row?);
        }
        Ok(list)
    })
}

#[tauri::command]
pub fn create_task(payload: serde_json::Value, db: State<'_, DbState>) -> AppResult<TaskItem> {
    let project_id = payload
        .get("project_id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::InvalidArgument("缺少 project_id".into()))?
        .to_string();
    let title = payload
        .get("title")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::InvalidArgument("任务标题不能为空".into()))?
        .to_string();
    let description = payload
        .get("description")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let status = payload
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("todo")
        .to_string();
    let priority = payload
        .get("priority")
        .and_then(|v| v.as_str())
        .unwrap_or("medium")
        .to_string();
    let due_date = payload
        .get("due_date")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let (linked_module, linked_rel_path) = parse_link_pair(
        payload.get("linked_module"),
        payload.get("linked_rel_path"),
    );

    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();

    with_conn(&db, |conn| {
        let max_order: f64 = conn
            .query_row(
                "SELECT COALESCE(MAX(sort_order), 0) FROM tasks WHERE project_id = ?1 AND status = ?2",
                params![project_id, status],
                |row| row.get(0),
            )
            .unwrap_or(0.0);

        conn.execute(
            "INSERT INTO tasks (
                id, project_id, title, description, status, priority,
                due_date, linked_module, linked_rel_path, sort_order,
                created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                id,
                project_id,
                title,
                description,
                status,
                priority,
                due_date,
                linked_module,
                linked_rel_path,
                max_order + 100.0,
                now,
                now
            ],
        )?;
        load_task(conn, &id)
    })
}

fn normalize_link_rel(raw: &str) -> String {
    raw.trim()
        .replace('\\', "/")
        .trim_matches('/')
        .to_string()
}

fn parse_link_pair(
    module_val: Option<&serde_json::Value>,
    rel_val: Option<&serde_json::Value>,
) -> (Option<String>, Option<String>) {
    let m = module_val
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let r = rel_val
        .and_then(|v| v.as_str())
        .map(normalize_link_rel)
        .filter(|s| !s.is_empty());
    match (m, r) {
        (Some(mk), Some(rp)) => (Some(mk), Some(rp)),
        _ => (None, None),
    }
}

#[tauri::command]
pub fn update_task(
    id: String,
    patch: serde_json::Value,
    db: State<'_, DbState>,
) -> AppResult<TaskItem> {
    let now = Utc::now().to_rfc3339();
    with_conn(&db, |conn| {
        let current = load_task(conn, &id)?;
        let title = patch
            .get("title")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&current.title)
            .to_string();
        let description = match patch.get("description") {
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
        let status = patch
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or(&current.status)
            .to_string();
        let priority = patch
            .get("priority")
            .and_then(|v| v.as_str())
            .unwrap_or(&current.priority)
            .to_string();
        let due_date = match patch.get("due_date") {
            Some(serde_json::Value::String(s)) => {
                let t = s.trim();
                if t.is_empty() {
                    None
                } else {
                    Some(t.to_string())
                }
            }
            Some(serde_json::Value::Null) => None,
            _ => current.due_date.clone(),
        };
        let sort_order = patch
            .get("sort_order")
            .and_then(|v| v.as_f64())
            .unwrap_or(current.sort_order);

        let (linked_module, linked_rel_path) =
            if patch.get("linked_module").is_some() || patch.get("linked_rel_path").is_some() {
                let raw_m = patch.get("linked_module");
                let raw_r = patch.get("linked_rel_path");
                if matches!(raw_m, Some(serde_json::Value::Null))
                    || matches!(raw_r, Some(serde_json::Value::Null))
                {
                    (None, None)
                } else {
                    let eff_m = match raw_m {
                        Some(serde_json::Value::String(s)) => {
                            let t = s.trim();
                            if t.is_empty() { None } else { Some(t.to_string()) }
                        }
                        _ => current.linked_module.clone(),
                    };
                    let eff_r = match raw_r {
                        Some(serde_json::Value::String(s)) => {
                            let t = normalize_link_rel(s);
                            if t.is_empty() { None } else { Some(t) }
                        }
                        _ => current.linked_rel_path.clone(),
                    };
                    match (eff_m, eff_r) {
                        (Some(m), Some(r)) => (Some(m), Some(r)),
                        _ => (None, None),
                    }
                }
            } else {
                (current.linked_module.clone(), current.linked_rel_path.clone())
            };

        conn.execute(
            "UPDATE tasks
             SET title = ?1, description = ?2, status = ?3, priority = ?4,
                 due_date = ?5, linked_module = ?6, linked_rel_path = ?7,
                 sort_order = ?8, updated_at = ?9
             WHERE id = ?10",
            params![
                title,
                description,
                status,
                priority,
                due_date,
                linked_module,
                linked_rel_path,
                sort_order,
                now,
                id
            ],
        )?;
        load_task(conn, &id)
    })
}

#[tauri::command]
pub fn delete_task(id: String, db: State<'_, DbState>) -> AppResult<()> {
    with_conn(&db, |conn| {
        conn.execute("DELETE FROM tasks WHERE id = ?1", [id])?;
        Ok(())
    })
}

#[tauri::command]
pub fn reorder_tasks(
    updates: Vec<serde_json::Value>,
    db: State<'_, DbState>,
) -> AppResult<()> {
    let now = Utc::now().to_rfc3339();
    with_conn(&db, |conn| {
        let tx = conn.unchecked_transaction()?;
        for item in updates {
            let id = match item.get("id").and_then(|v| v.as_str()) {
                Some(v) => v,
                None => continue,
            };
            let status = item.get("status").and_then(|v| v.as_str()).unwrap_or("todo");
            let sort_order = item.get("sort_order").and_then(|v| v.as_f64()).unwrap_or(0.0);
            tx.execute(
                "UPDATE tasks SET status = ?1, sort_order = ?2, updated_at = ?3 WHERE id = ?4",
                params![status, sort_order, now, id],
            )?;
        }
        tx.commit()?;
        Ok(())
    })
}
