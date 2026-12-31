use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local, Utc};
use rusqlite::{params, Connection};
use tauri::{AppHandle, State};

use crate::db::{with_conn, DbState};
use crate::error::{AppError, AppResult};
use crate::models::{FileEntry, FileNoteItem, GlobalSearchResult, ModuleEntryCheck};
use crate::services::watcher::WatcherState;
use crate::utils::{
    duplicate_dest_path, friendly_io_error, hidden_command, is_temp_or_system_file, is_within_dir,
    normalize_path, safe_join, unique_dest_path, validate_entry_name,
};

const MAX_IMAGE_PREVIEW_BYTES: u64 = 30 * 1024 * 1024;
const PREVIEWABLE_IMAGE_EXTS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "ico", "avif",
];
const SHAPEFILE_COMPANION_EXTS: &[&str] = &[
    "dbf", "shx", "prj", "cpg", "sbn", "sbx", "qix", "fix", "aih", "ain", "atx",
];

fn shapefile_stem_and_suffix<'a>(file_name: &'a str, base_stem_lower: &str) -> Option<&'a str> {
    let lower = file_name.to_lowercase();
    let compound_suffix = format!("{base_stem_lower}.shp.xml");
    if lower == compound_suffix {
        return Some(&file_name[file_name.len() - ".shp.xml".len()..]);
    }
    if let Some(dot_idx) = file_name.rfind('.') {
        let stem = &file_name[..dot_idx];
        let ext = &file_name[dot_idx + 1..];
        if stem.to_lowercase() == base_stem_lower
            && SHAPEFILE_COMPANION_EXTS.contains(&ext.to_lowercase().as_str())
        {
            return Some(&file_name[dot_idx..]);
        }
    }
    None
}

fn find_shapefile_companions_fs(path: &Path) -> Vec<PathBuf> {
    if !path.is_file() {
        return Vec::new();
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if ext != "shp" {
        return Vec::new();
    }
    let Some(stem) = path.file_stem().map(|s| s.to_string_lossy().to_lowercase()) else {
        return Vec::new();
    };
    let Some(parent) = path.parent() else {
        return Vec::new();
    };
    let Ok(read_dir) = fs::read_dir(parent) else {
        return Vec::new();
    };

    let mut companions = Vec::new();
    for entry in read_dir.flatten() {
        let entry_path = entry.path();
        if !entry_path.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if shapefile_stem_and_suffix(&name, &stem).is_some() {
            companions.push(entry_path);
        }
    }
    companions.sort_by(|a, b| {
        a.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
            .cmp(
                &b.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase(),
            )
    });
    companions
}

fn strip_shp_stem(name: &str) -> String {
    let lower = name.to_lowercase();
    if lower.ends_with(".shp") && name.len() > 4 {
        name[..name.len() - 4].to_string()
    } else {
        Path::new(name)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| name.to_string())
    }
}

fn normalize_rel_path(rel: &str) -> String {
    rel.trim()
        .replace('\\', "/")
        .trim_matches('/')
        .to_string()
}

fn escape_like_pattern(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

fn strip_windows_verbatim(path: &Path) -> String {
    let raw = normalize_path(path).to_string_lossy().to_string();
    raw.strip_prefix(r"\\?\")
        .unwrap_or(&raw)
        .to_string()
}

fn resolve_module_location(
    conn: &Connection,
    workspace_root: &Path,
    target: &Path,
) -> AppResult<Option<(String, String, String)>> {
    let target_str = strip_windows_verbatim(target);
    #[cfg(target_os = "windows")]
    let target_cmp = target_str.to_lowercase();
    #[cfg(not(target_os = "windows"))]
    let target_cmp = target_str.clone();

    let mut stmt = conn.prepare(
        "SELECT p.id, p.dir_name, m.module_key, m.folder_name
         FROM projects p
         JOIN project_modules m ON m.project_id = p.id
         WHERE m.folder_name IS NOT NULL",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
        ))
    })?;

    for row in rows {
        let (project_id, dir_name, module_key, folder_name) = row?;
        let base_path = workspace_root.join(&dir_name).join(&folder_name);
        let base_str = strip_windows_verbatim(&base_path);
        #[cfg(target_os = "windows")]
        let base_cmp = base_str.to_lowercase();
        #[cfg(not(target_os = "windows"))]
        let base_cmp = base_str.clone();

        let prefix = if base_cmp.ends_with('\\') || base_cmp.ends_with('/') {
            base_cmp.clone()
        } else {
            format!("{base_cmp}{}", std::path::MAIN_SEPARATOR)
        };

        if target_cmp.starts_with(&prefix) {
            let byte_offset = prefix.len();
            // Slice original target_str safely only if char boundary matches (true for ASCII prefixes; fallback to char count otherwise)
            let rel_raw = if target_str.len() == target_cmp.len() && target_str.is_char_boundary(byte_offset) {
                &target_str[byte_offset..]
            } else {
                let skip_chars = base_str.trim_end_matches(['\\', '/']).chars().count() + 1;
                let idx = target_str
                    .char_indices()
                    .nth(skip_chars)
                    .map(|(i, _)| i)
                    .unwrap_or(target_str.len());
                &target_str[idx..]
            };
            let rel = normalize_rel_path(rel_raw);
            if !rel.is_empty() {
                return Ok(Some((project_id, module_key, rel)));
            }
        }
    }
    Ok(None)
}

fn sync_file_notes_move(
    conn: &Connection,
    workspace_root: &Path,
    src: &Path,
    dst: &Path,
    is_dir: bool,
) -> AppResult<()> {
    let Some((spid, smod, srel)) = resolve_module_location(conn, workspace_root, src)? else {
        return Ok(());
    };
    let dst_loc = resolve_module_location(conn, workspace_root, dst)?;
    let Some((dpid, dmod, drel)) = dst_loc else {
        // Moved outside any module directory; delete old notes or leave as orphan
        return Ok(());
    };

    if spid == dpid && smod == dmod && srel == drel {
        return Ok(());
    }

    let now = Utc::now().to_rfc3339();
    let tx = conn.unchecked_transaction()?;

    // Move exact note if present
    let exact: Option<(String, Option<String>)> = tx
        .query_row(
            "SELECT note, tag FROM file_notes
             WHERE project_id = ?1 AND module_key = ?2 AND rel_path = ?3",
            params![spid, smod, srel],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .ok();

    if let Some((note, tag)) = exact {
        tx.execute(
            "DELETE FROM file_notes WHERE project_id = ?1 AND module_key = ?2 AND rel_path = ?3",
            params![spid, smod, srel],
        )?;
        tx.execute(
            "DELETE FROM file_notes WHERE project_id = ?1 AND module_key = ?2 AND rel_path = ?3",
            params![dpid, dmod, drel],
        )?;
        tx.execute(
            "INSERT INTO file_notes (project_id, module_key, rel_path, note, tag, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![dpid, dmod, drel, note, tag, now],
        )?;
    }

    // Move descendant notes if directory
    if is_dir {
        let prefix_exact = format!("{srel}/");
        let like_pattern = format!("{}%", escape_like_pattern(&prefix_exact));
        let descendants: Vec<(String, String, Option<String>)> = {
            let mut stmt = tx.prepare(
                "SELECT rel_path, note, tag FROM file_notes
                 WHERE project_id = ?1 AND module_key = ?2 AND rel_path LIKE ?3 ESCAPE '\\'",
            )?;
            let rows = stmt.query_map(params![spid, smod, like_pattern], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })?;
            let mut list = Vec::new();
            for r in rows {
                list.push(r?);
            }
            list
        };

        for (old_rel, note, tag) in descendants {
            let Some(suffix) = old_rel.strip_prefix(&prefix_exact) else {
                continue;
            };
            let new_rel = format!("{drel}/{suffix}");
            tx.execute(
                "DELETE FROM file_notes WHERE project_id = ?1 AND module_key = ?2 AND rel_path = ?3",
                params![spid, smod, old_rel],
            )?;
            tx.execute(
                "DELETE FROM file_notes WHERE project_id = ?1 AND module_key = ?2 AND rel_path = ?3",
                params![dpid, dmod, new_rel],
            )?;
            tx.execute(
                "INSERT INTO file_notes (project_id, module_key, rel_path, note, tag, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![dpid, dmod, new_rel, note, tag, now],
            )?;
        }
    }

    tx.commit()?;
    Ok(())
}

fn sync_task_links_move(
    conn: &Connection,
    workspace_root: &Path,
    src: &Path,
    dst: &Path,
    is_dir: bool,
) -> AppResult<()> {
    let Some((spid, smod, srel)) = resolve_module_location(conn, workspace_root, src)? else {
        return Ok(());
    };
    let Some((dpid, dmod, drel)) = resolve_module_location(conn, workspace_root, dst)? else {
        return Ok(());
    };
    if spid != dpid || (smod == dmod && srel == drel) {
        return Ok(());
    }

    let now = Utc::now().to_rfc3339();
    let tx = conn.unchecked_transaction()?;

    tx.execute(
        "UPDATE tasks
         SET linked_module = ?1, linked_rel_path = ?2, updated_at = ?3
         WHERE project_id = ?4 AND linked_module = ?5 AND linked_rel_path = ?6",
        params![dmod, drel, now, spid, smod, srel],
    )?;

    if is_dir {
        let prefix_exact = format!("{srel}/");
        let like_pattern = format!("{}%", escape_like_pattern(&prefix_exact));
        let descendants: Vec<(String, String)> = {
            let mut stmt = tx.prepare(
                "SELECT id, linked_rel_path FROM tasks
                 WHERE project_id = ?1 AND linked_module = ?2
                   AND linked_rel_path LIKE ?3 ESCAPE '\\'",
            )?;
            let rows = stmt.query_map(params![spid, smod, like_pattern], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?;
            let mut list = Vec::new();
            for r in rows {
                list.push(r?);
            }
            list
        };
        for (task_id, old_rel) in descendants {
            let Some(suffix) = old_rel.strip_prefix(&prefix_exact) else {
                continue;
            };
            let new_rel = format!("{drel}/{suffix}");
            tx.execute(
                "UPDATE tasks
                 SET linked_module = ?1, linked_rel_path = ?2, updated_at = ?3
                 WHERE id = ?4",
                params![dmod, new_rel, now, task_id],
            )?;
        }
    }

    tx.commit()?;
    Ok(())
}

fn delete_file_notes_for_path(
    conn: &Connection,
    workspace_root: &Path,
    target: &Path,
    is_dir: bool,
) -> AppResult<()> {
    let Some((pid, mkey, rel)) = resolve_module_location(conn, workspace_root, target)? else {
        return Ok(());
    };
    conn.execute(
        "DELETE FROM file_notes WHERE project_id = ?1 AND module_key = ?2 AND rel_path = ?3",
        params![pid, mkey, rel],
    )?;
    if is_dir {
        let like_pattern = format!("{}/%", escape_like_pattern(&rel));
        conn.execute(
            "DELETE FROM file_notes
             WHERE project_id = ?1 AND module_key = ?2 AND rel_path LIKE ?3 ESCAPE '\\'",
            params![pid, mkey, like_pattern],
        )?;
    }
    Ok(())
}

fn find_orphan_notes(
    conn: &Connection,
    workspace_root: &Path,
    project_id: &str,
    module_key: Option<&str>,
) -> AppResult<Vec<FileNoteItem>> {
    let dir_name: String = conn.query_row(
        "SELECT dir_name FROM projects WHERE id = ?1",
        [project_id],
        |row| row.get(0),
    )?;
    let project_dir = workspace_root.join(dir_name);

    let mut module_dirs: HashMap<String, Option<PathBuf>> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT module_key, folder_name FROM project_modules WHERE project_id = ?1",
        )?;
        let rows = stmt.query_map([project_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
        })?;
        for r in rows {
            let (mk, fname) = r?;
            module_dirs.insert(mk, fname.map(|f| project_dir.join(f)));
        }
    }

    let items: Vec<FileNoteItem> = {
        let mut list = Vec::new();
        if let Some(mk) = module_key {
            let mut stmt = conn.prepare(
                "SELECT project_id, module_key, rel_path, note, tag, updated_at
                 FROM file_notes
                 WHERE project_id = ?1 AND module_key = ?2
                 ORDER BY updated_at DESC",
            )?;
            let rows = stmt.query_map(params![project_id, mk], |row| {
                Ok(FileNoteItem {
                    project_id: row.get(0)?,
                    module_key: row.get(1)?,
                    rel_path: row.get(2)?,
                    note: row.get(3)?,
                    tag: row.get(4)?,
                    updated_at: row.get(5)?,
                })
            })?;
            for r in rows {
                list.push(r?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT project_id, module_key, rel_path, note, tag, updated_at
                 FROM file_notes
                 WHERE project_id = ?1
                 ORDER BY module_key ASC, updated_at DESC",
            )?;
            let rows = stmt.query_map([project_id], |row| {
                Ok(FileNoteItem {
                    project_id: row.get(0)?,
                    module_key: row.get(1)?,
                    rel_path: row.get(2)?,
                    note: row.get(3)?,
                    tag: row.get(4)?,
                    updated_at: row.get(5)?,
                })
            })?;
            for r in rows {
                list.push(r?);
            }
        }
        list
    };

    let orphans = items
        .into_iter()
        .filter(|item| match module_dirs.get(&item.module_key) {
            Some(Some(mod_dir)) => {
                if !mod_dir.exists() {
                    return true;
                }
                !safe_join(mod_dir, &item.rel_path)
                    .map(|p| p.exists())
                    .unwrap_or(false)
            }
            _ => true,
        })
        .collect();

    Ok(orphans)
}

fn get_workspace_root(db: &DbState) -> AppResult<PathBuf> {
    db.workspace_root
        .lock()
        .map_err(|_| AppError::InvalidArgument("工作目录锁状态异常".into()))?
        .clone()
        .ok_or(AppError::WorkspaceNotInitialized)
}

fn resolve_project_dir(db: &DbState, project_id: &str) -> AppResult<PathBuf> {
    let dir_name: String = with_conn(db, |conn| {
        conn.query_row(
            "SELECT dir_name FROM projects WHERE id = ?1",
            [project_id],
            |row| row.get(0),
        )
        .map_err(AppError::from)
    })?;
    Ok(get_workspace_root(db)?.join(dir_name))
}

fn resolve_module_dir(db: &DbState, project_id: &str, module_key: &str) -> AppResult<PathBuf> {
    let (dir_name, folder_name): (String, Option<String>) = with_conn(db, |conn| {
        conn.query_row(
            "SELECT p.dir_name, m.folder_name
             FROM projects p
             JOIN project_modules m ON m.project_id = p.id
             WHERE p.id = ?1 AND m.module_key = ?2",
            [project_id, module_key],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|_| AppError::InvalidArgument("未找到对应的项目或模块".into()))
    })?;

    let fname = folder_name.ok_or_else(|| AppError::InvalidArgument("该模块没有本地目录".into()))?;
    let module_dir = get_workspace_root(db)?.join(dir_name).join(fname);
    if !module_dir.exists() {
        fs::create_dir_all(&module_dir).map_err(friendly_io_error)?;
    }
    Ok(module_dir)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> AppResult<()> {
    fs::create_dir_all(dst).map_err(friendly_io_error)?;
    for entry in fs::read_dir(src).map_err(friendly_io_error)? {
        let entry = entry.map_err(friendly_io_error)?;
        let ty = entry.file_type().map_err(friendly_io_error)?;
        let dst_child = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &dst_child)?;
        } else {
            fs::copy(entry.path(), dst_child).map_err(friendly_io_error)?;
        }
    }
    Ok(())
}

fn copy_single_item(src: &Path, dest_dir: &Path, conflict_mode: &str) -> AppResult<()> {
    if !src.exists() {
        return Err(AppError::InvalidArgument(format!(
            "源路径不存在: {}",
            src.to_string_lossy()
        )));
    }
    let file_name = src
        .file_name()
        .ok_or_else(|| AppError::InvalidArgument("无法读取源文件名".into()))?
        .to_string_lossy()
        .to_string();

    let mut dst = dest_dir.join(&file_name);
    if dst.exists() {
        // Guard copying a directory into itself
        if src.is_dir() && is_within_dir(src, dest_dir) {
            return Err(AppError::InvalidArgument("不能将文件夹复制到其自身内部".into()));
        }
        match conflict_mode {
            "skip" => return Ok(()),
            "overwrite" => {
                if dst.is_dir() {
                    fs::remove_dir_all(&dst).map_err(friendly_io_error)?;
                } else {
                    fs::remove_file(&dst).map_err(friendly_io_error)?;
                }
            }
            _ => {
                dst = unique_dest_path(dest_dir, &file_name);
            }
        }
    } else if src.is_dir() && is_within_dir(src, dest_dir) {
        return Err(AppError::InvalidArgument("不能将文件夹复制到其自身内部".into()));
    }

    if src.is_dir() {
        copy_dir_recursive(src, &dst)
    } else {
        fs::copy(src, &dst).map_err(friendly_io_error)?;
        Ok(())
    }
}

fn move_single_item(
    src: &Path,
    dest_dir: &Path,
    conflict_mode: &str,
) -> AppResult<Option<PathBuf>> {
    if !src.exists() {
        return Err(AppError::InvalidArgument(format!(
            "源路径不存在: {}",
            src.to_string_lossy()
        )));
    }
    let file_name = src
        .file_name()
        .ok_or_else(|| AppError::InvalidArgument("无法读取源文件名".into()))?
        .to_string_lossy()
        .to_string();

    if src.is_dir() && is_within_dir(src, dest_dir) {
        return Err(AppError::InvalidArgument("不能将文件夹移动到其自身内部".into()));
    }

    let mut dst = dest_dir.join(&file_name);
    // Moving to same parent with same name is a no-op
    if let Some(src_parent) = src.parent() {
        if normalize_path(src_parent) == normalize_path(dest_dir) && dst.exists() {
            return Ok(None);
        }
    }

    if dst.exists() {
        match conflict_mode {
            "skip" => return Ok(None),
            "overwrite" => {
                if dst.is_dir() {
                    fs::remove_dir_all(&dst).map_err(friendly_io_error)?;
                } else {
                    fs::remove_file(&dst).map_err(friendly_io_error)?;
                }
            }
            _ => {
                dst = unique_dest_path(dest_dir, &file_name);
            }
        }
    }

    match fs::rename(src, &dst) {
        Ok(()) => Ok(Some(dst)),
        Err(_) => {
            // Cross-drive fallback: copy then remove
            if src.is_dir() {
                copy_dir_recursive(src, &dst)?;
                fs::remove_dir_all(src).map_err(friendly_io_error)?;
            } else {
                fs::copy(src, &dst).map_err(friendly_io_error)?;
                fs::remove_file(src).map_err(friendly_io_error)?;
            }
            Ok(Some(dst))
        }
    }
}

/// Ensure a target path stays within the workspace root (for safety on destructive ops).
fn ensure_inside_workspace(db: &DbState, target: &Path) -> AppResult<()> {
    let root = get_workspace_root(db)?;
    if !is_within_dir(&root, target) {
        return Err(AppError::InvalidArgument(
            "安全限制：目标路径不在当前工作目录内".into(),
        ));
    }
    Ok(())
}

#[tauri::command]
pub fn watch_project(
    project_id: String,
    app: AppHandle,
    db: State<'_, DbState>,
    watcher: State<'_, WatcherState>,
) -> AppResult<()> {
    let project_dir = resolve_project_dir(&db, &project_id)?;
    if !project_dir.is_dir() {
        return Err(AppError::InvalidArgument(format!(
            "项目目录不存在: {}",
            project_dir.to_string_lossy()
        )));
    }
    watcher.watch(app, project_id, &project_dir)
}

#[tauri::command]
pub fn unwatch_project(watcher: State<'_, WatcherState>) -> AppResult<()> {
    watcher.stop();
    Ok(())
}

#[tauri::command]
pub fn get_module_path(
    project_id: String,
    module_key: String,
    db: State<'_, DbState>,
) -> AppResult<String> {
    let dir = resolve_module_dir(&db, &project_id, &module_key)?;
    Ok(dir.to_string_lossy().to_string())
}

#[tauri::command]
pub fn open_project_dir(project_id: String, db: State<'_, DbState>) -> AppResult<()> {
    let project_dir = resolve_project_dir(&db, &project_id)?;
    if !project_dir.exists() {
        return Err(AppError::InvalidArgument("项目目录不存在".into()));
    }
    hidden_command("explorer").arg(&project_dir).spawn()?;
    Ok(())
}

#[tauri::command]
pub fn list_dir(
    project_id: String,
    module_key: String,
    sub_path: String,
    include_temp: bool,
    db: State<'_, DbState>,
) -> AppResult<Vec<FileEntry>> {
    let module_dir = resolve_module_dir(&db, &project_id, &module_key)?;
    let target_dir = safe_join(&module_dir, &sub_path)?;
    if !target_dir.is_dir() {
        return Err(AppError::InvalidArgument("目标文件夹不存在".into()));
    }

    let notes_map: HashMap<String, (Option<String>, Option<String>)> = with_conn(&db, |conn| {
        let mut stmt = conn.prepare(
            "SELECT rel_path, note, tag FROM file_notes
             WHERE project_id = ?1 AND module_key = ?2",
        )?;
        let rows = stmt.query_map(params![project_id, module_key], |row| {
            let rel: String = row.get(0)?;
            let note: String = row.get(1)?;
            let tag: Option<String> = row.get(2)?;
            Ok((rel, note, tag))
        })?;
        let mut map = HashMap::new();
        for r in rows {
            let (rel, note, tag) = r?;
            let clean_note = if note.trim().is_empty() {
                None
            } else {
                Some(note)
            };
            let clean_tag = tag.filter(|t| !t.trim().is_empty());
            map.insert(normalize_rel_path(&rel).to_lowercase(), (clean_note, clean_tag));
        }
        Ok(map)
    })?;

    let mut entries = Vec::new();
    for item in fs::read_dir(&target_dir).map_err(friendly_io_error)? {
        let item = item.map_err(friendly_io_error)?;
        let name = item.file_name().to_string_lossy().to_string();
        if !include_temp && is_temp_or_system_file(&name) {
            continue;
        }
        let path = item.path();
        let meta = match item.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        let is_dir = meta.is_dir();
        let size = if is_dir { 0 } else { meta.len() };
        let modified_at = meta.modified().ok().map(|t| {
            let dt: DateTime<Local> = t.into();
            dt.format("%Y-%m-%d %H:%M").to_string()
        });
        let extension = if is_dir {
            None
        } else {
            path.extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .filter(|e| !e.is_empty())
        };
        let normalized_sub = normalize_rel_path(&sub_path);
        let rel_path = if normalized_sub.is_empty() {
            name.clone()
        } else {
            format!("{normalized_sub}/{name}")
        };
        let (note, tag) = notes_map
            .get(&rel_path.to_lowercase())
            .cloned()
            .unwrap_or((None, None));

        entries.push(FileEntry {
            name,
            path: path.to_string_lossy().to_string(),
            rel_path,
            is_dir,
            size,
            modified_at,
            extension,
            note,
            tag,
        });
    }

    entries.sort_by(|a, b| match (a.is_dir, b.is_dir) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });

    Ok(entries)
}

#[tauri::command]
pub fn create_folder(
    target: String,
    name: String,
    db: State<'_, DbState>,
) -> AppResult<String> {
    let valid_name = validate_entry_name(&name)?;
    let target_dir = PathBuf::from(&target);
    ensure_inside_workspace(&db, &target_dir)?;
    let new_dir = target_dir.join(&valid_name);
    if new_dir.exists() {
        return Err(AppError::InvalidArgument(format!("已存在同名项: {valid_name}")));
    }
    fs::create_dir_all(&new_dir).map_err(friendly_io_error)?;
    Ok(new_dir.to_string_lossy().to_string())
}

#[tauri::command]
pub fn create_empty_file(
    target: String,
    name: String,
    db: State<'_, DbState>,
) -> AppResult<String> {
    let valid_name = validate_entry_name(&name)?;
    let target_dir = PathBuf::from(&target);
    ensure_inside_workspace(&db, &target_dir)?;
    let new_file = target_dir.join(&valid_name);
    if new_file.exists() {
        return Err(AppError::InvalidArgument(format!("已存在同名文件: {valid_name}")));
    }
    fs::write(&new_file, "").map_err(friendly_io_error)?;
    Ok(new_file.to_string_lossy().to_string())
}

#[tauri::command]
pub fn copy_items(
    sources: Vec<String>,
    dest_dir: String,
    conflict_mode: String,
    db: State<'_, DbState>,
) -> AppResult<()> {
    let dst = PathBuf::from(&dest_dir);
    ensure_inside_workspace(&db, &dst)?;
    if !dst.is_dir() {
        return Err(AppError::InvalidArgument("目标文件夹不存在".into()));
    }
    // Note: sources may originate OUTSIDE the workspace (external drag & drop / import).
    for src in sources {
        copy_single_item(Path::new(&src), &dst, &conflict_mode)?;
    }
    Ok(())
}

#[tauri::command]
pub fn move_items(
    sources: Vec<String>,
    dest_dir: String,
    conflict_mode: String,
    db: State<'_, DbState>,
) -> AppResult<()> {
    let dst = PathBuf::from(&dest_dir);
    ensure_inside_workspace(&db, &dst)?;
    if !dst.is_dir() {
        return Err(AppError::InvalidArgument("目标文件夹不存在".into()));
    }
    let root = get_workspace_root(&db)?;
    for src in sources {
        let src_path = PathBuf::from(&src);
        let is_dir = src_path.is_dir();
        if let Some(final_dst) = move_single_item(&src_path, &dst, &conflict_mode)? {
            let _ = with_conn(&db, |conn| {
                sync_file_notes_move(conn, &root, &src_path, &final_dst, is_dir)?;
                sync_task_links_move(conn, &root, &src_path, &final_dst, is_dir)
            });
        }
    }
    Ok(())
}

#[tauri::command]
pub fn duplicate_item(path: String, db: State<'_, DbState>) -> AppResult<String> {
    let src = PathBuf::from(&path);
    ensure_inside_workspace(&db, &src)?;
    if !src.exists() {
        return Err(AppError::InvalidArgument("源文件或文件夹不存在".into()));
    }
    let dst = duplicate_dest_path(&src);
    if src.is_dir() {
        copy_dir_recursive(&src, &dst)?;
    } else {
        fs::copy(&src, &dst).map_err(friendly_io_error)?;
    }
    Ok(dst.to_string_lossy().to_string())
}

#[tauri::command]
pub fn find_shapefile_companions(
    path: String,
    db: State<'_, DbState>,
) -> AppResult<Vec<String>> {
    let target = PathBuf::from(&path);
    ensure_inside_workspace(&db, &target)?;
    Ok(find_shapefile_companions_fs(&target)
        .into_iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect())
}

#[tauri::command]
pub fn rename_item(
    path: String,
    new_name: String,
    include_companions: Option<bool>,
    db: State<'_, DbState>,
) -> AppResult<String> {
    let valid_name = validate_entry_name(&new_name)?;
    let src = PathBuf::from(&path);
    ensure_inside_workspace(&db, &src)?;
    let parent = src
        .parent()
        .ok_or_else(|| AppError::InvalidArgument("无法定位父目录".into()))?;
    let dst = parent.join(&valid_name);
    if dst == src {
        return Ok(path);
    }
    // Allow case-only rename on Windows
    let same_ci = src
        .file_name()
        .map(|s| s.to_string_lossy().eq_ignore_ascii_case(&valid_name))
        .unwrap_or(false);
    if dst.exists() && !same_ci {
        return Err(AppError::InvalidArgument(format!("已存在同名项: {valid_name}")));
    }

    let rename_pairs = if include_companions.unwrap_or(false) {
        let companions = find_shapefile_companions_fs(&src);
        let old_stem_lower = src
            .file_stem()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let new_stem = strip_shp_stem(&valid_name);

        let mut pairs: Vec<(PathBuf, PathBuf)> = Vec::new();
        for comp_src in companions {
            let Some(comp_name) = comp_src.file_name().map(|s| s.to_string_lossy().to_string()) else {
                continue;
            };
            let Some(suffix) = shapefile_stem_and_suffix(&comp_name, &old_stem_lower) else {
                continue;
            };
            let new_comp_name = format!("{new_stem}{suffix}");
            let comp_dst = parent.join(&new_comp_name);
            let comp_same_ci = comp_name.eq_ignore_ascii_case(&new_comp_name);
            if comp_dst.exists() && !comp_same_ci {
                return Err(AppError::InvalidArgument(format!(
                    "伴生文件目标已存在，已取消联动重命名: {new_comp_name}"
                )));
            }
            pairs.push((comp_src, comp_dst));
        }
        pairs
    } else {
        Vec::new()
    };

    let is_dir = src.is_dir();
    fs::rename(&src, &dst).map_err(friendly_io_error)?;
    let root = get_workspace_root(&db)?;
    let _ = with_conn(&db, |conn| {
        sync_file_notes_move(conn, &root, &src, &dst, is_dir)?;
        sync_task_links_move(conn, &root, &src, &dst, is_dir)
    });

    for (comp_src, comp_dst) in rename_pairs {
        if comp_src == comp_dst {
            continue;
        }
        fs::rename(&comp_src, &comp_dst).map_err(friendly_io_error)?;
        let _ = with_conn(&db, |conn| {
            sync_file_notes_move(conn, &root, &comp_src, &comp_dst, false)?;
            sync_task_links_move(conn, &root, &comp_src, &comp_dst, false)
        });
    }

    Ok(dst.to_string_lossy().to_string())
}

#[tauri::command]
pub fn trash_items(paths: Vec<String>, db: State<'_, DbState>) -> AppResult<()> {
    let root = get_workspace_root(&db)?;
    for p in &paths {
        let target = PathBuf::from(p);
        ensure_inside_workspace(&db, &target)?;
        if target.exists() {
            let is_dir = target.is_dir();
            trash::delete(&target).map_err(|e| {
                AppError::InvalidArgument(format!(
                    "移至回收站失败（文件可能正被占用）: {e}"
                ))
            })?;
            let _ = with_conn(&db, |conn| {
                delete_file_notes_for_path(conn, &root, &target, is_dir)
            });
        }
    }
    Ok(())
}

#[tauri::command]
pub fn open_default(path: String) -> AppResult<()> {
    let p = Path::new(&path);
    if !p.exists() {
        return Err(AppError::InvalidArgument("文件或文件夹不存在".into()));
    }
    #[cfg(target_os = "windows")]
    {
        hidden_command("cmd")
            .args(["/C", "start", "", &path])
            .spawn()?;
    }
    #[cfg(not(target_os = "windows"))]
    {
        hidden_command("open").arg(&path).spawn()?;
    }
    Ok(())
}

#[tauri::command]
pub fn reveal_in_explorer(path: String) -> AppResult<()> {
    let p = Path::new(&path);
    if !p.exists() {
        return Err(AppError::InvalidArgument("文件或文件夹不存在".into()));
    }
    #[cfg(target_os = "windows")]
    {
        if p.is_file() {
            hidden_command("explorer")
                .args([format!("/select,{}", p.to_string_lossy())])
                .spawn()?;
        } else {
            hidden_command("explorer").arg(p).spawn()?;
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        hidden_command("open").arg(p).spawn()?;
    }
    Ok(())
}

#[tauri::command]
pub fn save_file_note(
    project_id: String,
    module_key: String,
    rel_path: String,
    note: String,
    tag: Option<String>,
    db: State<'_, DbState>,
) -> AppResult<()> {
    let rel = normalize_rel_path(&rel_path);
    if rel.is_empty() {
        return Err(AppError::InvalidArgument("文件路径不能为空".into()));
    }
    let clean_note = note.trim().to_string();
    let clean_tag = tag
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());

    with_conn(&db, |conn| {
        if clean_note.is_empty() && clean_tag.is_none() {
            conn.execute(
                "DELETE FROM file_notes
                 WHERE project_id = ?1 AND module_key = ?2 AND rel_path = ?3",
                params![project_id, module_key, rel],
            )?;
        } else {
            let now = Utc::now().to_rfc3339();
            conn.execute(
                "INSERT INTO file_notes (project_id, module_key, rel_path, note, tag, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(project_id, module_key, rel_path)
                 DO UPDATE SET note = excluded.note,
                               tag = excluded.tag,
                               updated_at = excluded.updated_at",
                params![project_id, module_key, rel, clean_note, clean_tag, now],
            )?;
        }
        Ok(())
    })
}

#[tauri::command]
pub fn list_orphan_notes(
    project_id: String,
    module_key: Option<String>,
    db: State<'_, DbState>,
) -> AppResult<Vec<FileNoteItem>> {
    let root = get_workspace_root(&db)?;
    with_conn(&db, |conn| {
        find_orphan_notes(conn, &root, &project_id, module_key.as_deref())
    })
}

#[tauri::command]
pub fn cleanup_orphan_notes(
    project_id: String,
    module_key: Option<String>,
    db: State<'_, DbState>,
) -> AppResult<usize> {
    let root = get_workspace_root(&db)?;
    with_conn(&db, |conn| {
        let orphans = find_orphan_notes(conn, &root, &project_id, module_key.as_deref())?;
        if orphans.is_empty() {
            return Ok(0);
        }
        let tx = conn.unchecked_transaction()?;
        for item in &orphans {
            tx.execute(
                "DELETE FROM file_notes
                 WHERE project_id = ?1 AND module_key = ?2 AND rel_path = ?3",
                params![item.project_id, item.module_key, item.rel_path],
            )?;
        }
        tx.commit()?;
        Ok(orphans.len())
    })
}

#[tauri::command]
pub fn check_module_entry(
    project_id: String,
    module_key: String,
    rel_path: String,
    db: State<'_, DbState>,
) -> AppResult<ModuleEntryCheck> {
    let dir_name_and_folder: Option<(String, Option<String>)> = with_conn(&db, |conn| {
        Ok(conn
            .query_row(
                "SELECT p.dir_name, m.folder_name
                 FROM projects p
                 JOIN project_modules m ON m.project_id = p.id
                 WHERE p.id = ?1 AND m.module_key = ?2",
                params![project_id, module_key],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .ok())
    })?;

    let Some((dir_name, Some(folder_name))) = dir_name_and_folder else {
        return Ok(ModuleEntryCheck {
            exists: false,
            is_dir: false,
            abs_path: String::new(),
        });
    };

    let module_dir = get_workspace_root(&db)?.join(dir_name).join(folder_name);
    let normalized = normalize_rel_path(&rel_path);
    let target = safe_join(&module_dir, &normalized)?;
    let exists = target.exists();
    let is_dir = exists && target.is_dir();

    Ok(ModuleEntryCheck {
        exists,
        is_dir,
        abs_path: target.to_string_lossy().to_string(),
    })
}

struct SearchContext<'a> {
    module_dir: &'a Path,
    project_id: &'a str,
    project_name: &'a str,
    module_key: &'a str,
    query_lower: &'a str,
    seen_notes: &'a HashSet<String>,
    max_results: usize,
}

fn walk_files_for_search(
    ctx: &SearchContext<'_>,
    current_dir: &Path,
    depth: usize,
    out: &mut Vec<GlobalSearchResult>,
) {
    if depth > 5 || out.len() >= ctx.max_results {
        return;
    }
    let Ok(read_dir) = fs::read_dir(current_dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        if out.len() >= ctx.max_results {
            return;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if is_temp_or_system_file(&name) {
            continue;
        }
        let path = entry.path();
        let is_dir = path.is_dir();
        let rel = path
            .strip_prefix(ctx.module_dir)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");

        if name.to_lowercase().contains(ctx.query_lower) {
            let dedup_key = format!(
                "{}|{}|{}",
                ctx.project_id,
                ctx.module_key,
                rel.to_lowercase()
            );
            if !ctx.seen_notes.contains(&dedup_key) {
                out.push(GlobalSearchResult {
                    kind: "file".into(),
                    project_id: ctx.project_id.to_string(),
                    project_name: ctx.project_name.to_string(),
                    module_key: Some(ctx.module_key.to_string()),
                    rel_path: Some(rel),
                    title: name.clone(),
                    subtitle: None,
                    tag: None,
                    is_dir,
                });
            }
        }

        // GIS-friendly: don't recurse into .gdb binary geodatabase internals
        if is_dir && !name.to_lowercase().ends_with(".gdb") {
            walk_files_for_search(ctx, &path, depth + 1, out);
        }
    }
}

fn global_search_inner(
    conn: &Connection,
    workspace_root: &Path,
    query: &str,
    limit: usize,
) -> AppResult<Vec<GlobalSearchResult>> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let max_total = limit.clamp(1, 100);
    let mut results = Vec::new();

    // 1. Projects
    let mut project_names: HashMap<String, String> = HashMap::new();
    let mut project_dirs: Vec<(String, String, String)> = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, name, dir_name, description, tags, status
             FROM projects
             ORDER BY is_pinned DESC, updated_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
            ))
        })?;
        for r in rows {
            let (id, name, dir_name, desc, tags_raw, status) = r?;
            project_names.insert(id.clone(), name.clone());
            project_dirs.push((id.clone(), name.clone(), dir_name));
            if results.len() < max_total {
                let tags: Vec<String> = serde_json::from_str(&tags_raw).unwrap_or_default();
                let hit = name.to_lowercase().contains(&q)
                    || desc
                        .as_deref()
                        .map(|d| d.to_lowercase().contains(&q))
                        .unwrap_or(false)
                    || tags.iter().any(|t| t.to_lowercase().contains(&q));
                if hit {
                    let status_label = match status.as_str() {
                        "paused" => "已暂停",
                        "archived" => "已归档",
                        _ => "进行中",
                    };
                    results.push(GlobalSearchResult {
                        kind: "project".into(),
                        project_id: id,
                        project_name: name.clone(),
                        module_key: None,
                        rel_path: None,
                        title: name,
                        subtitle: desc.filter(|s| !s.trim().is_empty()),
                        tag: Some(status_label.into()),
                        is_dir: true,
                    });
                }
            }
        }
    }

    // 2. Tasks
    if results.len() < max_total {
        let mut stmt = conn.prepare(
            "SELECT id, project_id, title, description, status, linked_module, linked_rel_path
             FROM tasks
             ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, Option<String>>(6)?,
            ))
        })?;
        let task_cap = (results.len() + 20).min(max_total);
        for r in rows {
            if results.len() >= task_cap {
                break;
            }
            let (pid, title, desc, status, linked_mod, linked_rel) = r?;
            let hit = title.to_lowercase().contains(&q)
                || desc
                    .as_deref()
                    .map(|d| d.to_lowercase().contains(&q))
                    .unwrap_or(false)
                || linked_rel
                    .as_deref()
                    .map(|p| p.to_lowercase().contains(&q))
                    .unwrap_or(false);
            if hit {
                let pname = project_names.get(&pid).cloned().unwrap_or_default();
                let status_label = match status.as_str() {
                    "in_progress" => "进行中",
                    "review" => "待确认",
                    "done" => "已完成",
                    _ => "待办",
                };
                results.push(GlobalSearchResult {
                    kind: "task".into(),
                    project_id: pid,
                    project_name: pname,
                    module_key: linked_mod.or_else(|| Some("tasks".into())),
                    rel_path: linked_rel,
                    title,
                    subtitle: desc.filter(|s| !s.trim().is_empty()),
                    tag: Some(status_label.into()),
                    is_dir: false,
                });
            }
        }
    }

    // 3. File notes & tags
    let mut seen_notes = HashSet::new();
    if results.len() < max_total {
        let mut stmt = conn.prepare(
            "SELECT project_id, module_key, rel_path, note, tag
             FROM file_notes
             ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<String>>(4)?,
            ))
        })?;
        let note_cap = (results.len() + 20).min(max_total);
        for r in rows {
            if results.len() >= note_cap {
                break;
            }
            let (pid, mkey, rel, note, tag) = r?;
            let hit = rel.to_lowercase().contains(&q)
                || note.to_lowercase().contains(&q)
                || tag
                    .as_deref()
                    .map(|t| t.to_lowercase().contains(&q))
                    .unwrap_or(false);
            if hit {
                let pname = project_names.get(&pid).cloned().unwrap_or_default();
                let base_name = rel.rsplit('/').next().unwrap_or(&rel).to_string();
                seen_notes.insert(format!("{pid}|{mkey}|{}", rel.to_lowercase()));
                results.push(GlobalSearchResult {
                    kind: "note".into(),
                    project_id: pid,
                    project_name: pname,
                    module_key: Some(mkey),
                    rel_path: Some(rel),
                    title: base_name,
                    subtitle: if note.trim().is_empty() { None } else { Some(note) },
                    tag,
                    is_dir: false,
                });
            }
        }
    }

    // 4. Real disk files inside enabled file modules
    if results.len() < max_total {
        for (pid, pname, dir_name) in project_dirs {
            if results.len() >= max_total {
                break;
            }
            let mut stmt = conn.prepare(
                "SELECT module_key, folder_name FROM project_modules
                 WHERE project_id = ?1 AND enabled = 1 AND folder_name IS NOT NULL
                   AND module_key IN ('reference', 'ui_design', 'feedback', 'delivery')",
            )?;
            let mods: Vec<(String, String)> = stmt
                .query_map([&pid], |row| Ok((row.get(0)?, row.get(1)?)))?
                .filter_map(|r| r.ok())
                .collect();
            for (mkey, fname) in mods {
                let mod_dir = workspace_root.join(&dir_name).join(&fname);
                if mod_dir.is_dir() {
                    let ctx = SearchContext {
                        module_dir: &mod_dir,
                        project_id: &pid,
                        project_name: &pname,
                        module_key: &mkey,
                        query_lower: &q,
                        seen_notes: &seen_notes,
                        max_results: max_total,
                    };
                    walk_files_for_search(&ctx, &mod_dir, 0, &mut results);
                }
            }
        }
    }

    Ok(results)
}

#[tauri::command]
pub fn global_search(
    query: String,
    limit: Option<usize>,
    db: State<'_, DbState>,
) -> AppResult<Vec<GlobalSearchResult>> {
    let root = get_workspace_root(&db)?;
    with_conn(&db, |conn| {
        global_search_inner(conn, &root, &query, limit.unwrap_or(50))
    })
}

#[tauri::command]
pub fn read_image_preview(
    path: String,
    db: State<'_, DbState>,
) -> AppResult<tauri::ipc::Response> {
    let target = PathBuf::from(&path);
    ensure_inside_workspace(&db, &target)?;
    if !target.is_file() {
        return Err(AppError::InvalidArgument("图片文件不存在".into()));
    }
    let ext = target
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if !PREVIEWABLE_IMAGE_EXTS.contains(&ext.as_str()) {
        return Err(AppError::InvalidArgument("不支持的图片预览格式".into()));
    }
    let meta = fs::metadata(&target).map_err(friendly_io_error)?;
    if meta.len() > MAX_IMAGE_PREVIEW_BYTES {
        return Err(AppError::InvalidArgument(
            "图片超过 30 MB，请使用系统默认程序打开".into(),
        ));
    }
    let bytes = fs::read(&target).map_err(friendly_io_error)?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::run_migrations;

    fn setup_test_db(root: &Path) -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        run_migrations(&conn).unwrap();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO projects (id, name, dir_name, project_type, status, tags, is_pinned, created_at, updated_at)
             VALUES ('p1', 'Demo', 'demo', 'software', 'active', '[]', 0, ?1, ?1)",
            [now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO project_modules (project_id, module_key, enabled, folder_name, sort_order)
             VALUES ('p1', 'feedback', 1, '04_feedback', 3),
                    ('p1', 'delivery', 1, '05_delivery', 4)",
            [],
        )
        .unwrap();
        fs::create_dir_all(root.join("demo").join("04_feedback")).unwrap();
        fs::create_dir_all(root.join("demo").join("05_delivery")).unwrap();
        conn
    }

    #[test]
    fn normalizes_rel_paths() {
        assert_eq!(normalize_rel_path(r"\2026-12-31_评审\a.png\"), "2026-12-31_评审/a.png");
        assert_eq!(normalize_rel_path("  /sub//"), "sub");
    }

    #[test]
    fn syncs_notes_on_dir_rename_and_detects_orphans() {
        let tmp = std::env::temp_dir().join(format!("ph_notes_test_{}", uuid::Uuid::new_v4()));
        let conn = setup_test_db(&tmp);
        let old_dir = tmp.join("demo").join("04_feedback").join("batch_a");
        let new_dir = tmp.join("demo").join("04_feedback").join("batch_b");
        fs::create_dir_all(&old_dir).unwrap();
        fs::write(old_dir.join("doc.docx"), "ok").unwrap();

        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO file_notes (project_id, module_key, rel_path, note, tag, updated_at)
             VALUES ('p1', 'feedback', 'batch_a', '目录备注', '定稿', ?1),
                    ('p1', 'feedback', 'batch_a/doc.docx', '文档备注', '待确认', ?1),
                    ('p1', 'feedback', 'batch_a_other/keep.txt', '不应误伤', NULL, ?1)",
            [now],
        )
        .unwrap();

        // Simulate folder rename
        fs::rename(&old_dir, &new_dir).unwrap();
        sync_file_notes_move(&conn, &tmp, &old_dir, &new_dir, true).unwrap();

        let mut rels: Vec<String> = {
            let mut stmt = conn
                .prepare("SELECT rel_path FROM file_notes ORDER BY rel_path")
                .unwrap();
            stmt.query_map([], |r| r.get(0))
                .unwrap()
                .map(|r| r.unwrap())
                .collect()
        };
        rels.sort();
        assert_eq!(
            rels,
            vec!["batch_a_other/keep.txt", "batch_b", "batch_b/doc.docx"]
        );

        // Orphan check: batch_a_other/keep.txt does not exist on disk
        let orphans = find_orphan_notes(&conn, &tmp, "p1", Some("feedback")).unwrap();
        assert_eq!(orphans.len(), 1);
        assert_eq!(orphans[0].rel_path, "batch_a_other/keep.txt");

        // Cleanup removes only missing note
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn syncs_notes_across_modules() {
        let tmp = std::env::temp_dir().join(format!("ph_cross_mod_{}", uuid::Uuid::new_v4()));
        let conn = setup_test_db(&tmp);
        let src = tmp.join("demo").join("04_feedback").join("spec.pdf");
        let dst = tmp.join("demo").join("05_delivery").join("spec.pdf");
        fs::write(&src, "pdf").unwrap();

        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO file_notes (project_id, module_key, rel_path, note, tag, updated_at)
             VALUES ('p1', 'feedback', 'spec.pdf', '最终版', '已外发', ?1)",
            [now],
        )
        .unwrap();

        fs::rename(&src, &dst).unwrap();
        sync_file_notes_move(&conn, &tmp, &src, &dst, false).unwrap();

        let row: (String, String, String) = conn
            .query_row(
                "SELECT module_key, rel_path, note FROM file_notes",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(row, ("delivery".into(), "spec.pdf".into(), "最终版".into()));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn syncs_task_links_on_dir_rename_and_cross_module_move() {
        let tmp = std::env::temp_dir().join(format!("ph_task_link_{}", uuid::Uuid::new_v4()));
        let conn = setup_test_db(&tmp);
        let old_dir = tmp.join("demo").join("04_feedback").join("round1");
        let new_dir = tmp.join("demo").join("05_delivery").join("round1_final");
        fs::create_dir_all(&old_dir).unwrap();
        fs::write(old_dir.join("report.pdf"), "ok").unwrap();

        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO tasks (id, project_id, title, status, priority, linked_module, linked_rel_path, sort_order, created_at, updated_at)
             VALUES ('t1', 'p1', '评审', 'todo', 'high', 'feedback', 'round1', 100, ?1, ?1),
                    ('t2', 'p1', '改报告', 'todo', 'medium', 'feedback', 'round1/report.pdf', 200, ?1, ?1),
                    ('t3', 'p1', '无关', 'todo', 'low', 'feedback', 'round10/keep.pdf', 300, ?1, ?1)",
            [now],
        )
        .unwrap();

        fs::rename(&old_dir, &new_dir).unwrap();
        sync_task_links_move(&conn, &tmp, &old_dir, &new_dir, true).unwrap();

        let mut rows: Vec<(String, String, String)> = {
            let mut stmt = conn
                .prepare("SELECT id, linked_module, linked_rel_path FROM tasks ORDER BY id")
                .unwrap();
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .unwrap()
                .map(|r| r.unwrap())
                .collect()
        };
        rows.sort();
        assert_eq!(
            rows,
            vec![
                ("t1".into(), "delivery".into(), "round1_final".into()),
                ("t2".into(), "delivery".into(), "round1_final/report.pdf".into()),
                ("t3".into(), "feedback".into(), "round10/keep.pdf".into()),
            ]
        );

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn detects_shapefile_companions_accurately() {
        let tmp = std::env::temp_dir().join(format!("ph_shp_test_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        let shp = tmp.join("roads.shp");
        fs::write(&shp, "").unwrap();
        for name in [
            "roads.dbf",
            "roads.SHX",
            "roads.prj",
            "roads.cpg",
            "roads.sbn",
            "roads.sbx",
            "roads.shp.xml",
            "roads_v2.dbf",
            "roads.txt",
        ] {
            fs::write(tmp.join(name), "").unwrap();
        }

        let found: Vec<String> = find_shapefile_companions_fs(&shp)
            .into_iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().to_string())
            .collect();

        assert_eq!(
            found,
            vec![
                "roads.cpg",
                "roads.dbf",
                "roads.prj",
                "roads.sbn",
                "roads.sbx",
                "roads.shp.xml",
                "roads.SHX",
            ]
        );
        assert_eq!(strip_shp_stem("roads_new.SHP"), "roads_new");

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn global_search_finds_projects_tasks_notes_and_files() {
        let tmp = std::env::temp_dir().join(format!("ph_gsearch_{}", uuid::Uuid::new_v4()));
        let conn = setup_test_db(&tmp);
        let fb = tmp.join("demo").join("04_feedback");
        fs::write(fb.join("gis_边界.pdf"), "pdf").unwrap();
        fs::create_dir_all(fb.join("data.gdb")).unwrap();
        fs::write(fb.join("data.gdb").join("gis_internal.bin"), "bin").unwrap();

        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO tasks (id, project_id, title, status, priority, sort_order, created_at, updated_at)
             VALUES ('t1', 'p1', '校核 GIS 坐标系', 'todo', 'high', 100, ?1, ?1)",
            [&now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO file_notes (project_id, module_key, rel_path, note, tag, updated_at)
             VALUES ('p1', 'feedback', 'gis_边界.pdf', 'CGCS2000 终稿', '定稿', ?1)",
            [&now],
        )
        .unwrap();

        let results = global_search_inner(&conn, &tmp, "gis", 50).unwrap();
        assert!(results.iter().any(|r| r.kind == "task" && r.title.contains("GIS")));
        assert!(results.iter().any(|r| r.kind == "note" && r.title == "gis_边界.pdf"));
        // .gdb internal file must not be crawled
        assert!(!results.iter().any(|r| r.title == "gis_internal.bin"));
        // File already matched via note is deduplicated
        assert_eq!(
            results
                .iter()
                .filter(|r| r.title == "gis_边界.pdf")
                .count(),
            1
        );

        let _ = fs::remove_dir_all(&tmp);
    }
}
