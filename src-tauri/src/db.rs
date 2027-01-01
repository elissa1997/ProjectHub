use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::Connection;

use crate::error::{AppError, AppResult};

pub const META_DIR_NAME: &str = ".projecthub";
pub const DB_FILE_NAME: &str = "workspace.db";
pub const BACKUPS_DIR_NAME: &str = "backups";

pub struct DbState {
    pub conn: Mutex<Option<Connection>>,
    pub workspace_root: Mutex<Option<PathBuf>>,
}

impl Default for DbState {
    fn default() -> Self {
        Self {
            conn: Mutex::new(None),
            workspace_root: Mutex::new(None),
        }
    }
}

pub fn init_database(root: &Path) -> AppResult<(Connection, PathBuf)> {
    let meta_dir = root.join(META_DIR_NAME);
    let backups_dir = meta_dir.join(BACKUPS_DIR_NAME);
    std::fs::create_dir_all(&backups_dir)?;

    let db_path = meta_dir.join(DB_FILE_NAME);
    let conn = Connection::open(&db_path)?;
    conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
    run_migrations(&conn)?;
    Ok((conn, db_path))
}

pub fn run_migrations(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS settings (
            key   TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS external_tools (
            id              TEXT PRIMARY KEY,
            name            TEXT NOT NULL,
            exe_path        TEXT NOT NULL,
            args_template   TEXT NOT NULL DEFAULT '"{path}"',
            kind            TEXT NOT NULL,
            icon_key        TEXT,
            show_in_toolbar INTEGER NOT NULL DEFAULT 0,
            is_default      INTEGER NOT NULL DEFAULT 0,
            enabled         INTEGER NOT NULL DEFAULT 1,
            run_as_admin    INTEGER NOT NULL DEFAULT 0,
            sort_order      INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS projects (
            id           TEXT PRIMARY KEY,
            name         TEXT NOT NULL,
            dir_name     TEXT NOT NULL UNIQUE,
            project_type TEXT NOT NULL,
            status       TEXT NOT NULL DEFAULT 'active',
            description  TEXT,
            tags         TEXT NOT NULL DEFAULT '[]',
            code_scan_mode TEXT NOT NULL DEFAULT 'auto',
            is_pinned    INTEGER NOT NULL DEFAULT 0,
            created_at   TEXT NOT NULL,
            updated_at   TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS project_modules (
            project_id  TEXT NOT NULL,
            module_key  TEXT NOT NULL,
            enabled     INTEGER NOT NULL DEFAULT 1,
            folder_name TEXT,
            sort_order  INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (project_id, module_key),
            FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS code_repos (
            id                TEXT PRIMARY KEY,
            project_id        TEXT NOT NULL,
            name              TEXT NOT NULL,
            rel_path          TEXT NOT NULL,
            vcs_type          TEXT NOT NULL,
            has_git           INTEGER NOT NULL DEFAULT 0,
            has_svn           INTEGER NOT NULL DEFAULT 0,
            preferred_tool_id TEXT,
            FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE,
            FOREIGN KEY (preferred_tool_id) REFERENCES external_tools(id) ON DELETE SET NULL
        );

        CREATE TABLE IF NOT EXISTS file_notes (
            project_id TEXT NOT NULL,
            module_key TEXT NOT NULL,
            rel_path   TEXT NOT NULL,
            note       TEXT NOT NULL DEFAULT '',
            tag        TEXT,
            updated_at TEXT NOT NULL,
            PRIMARY KEY (project_id, module_key, rel_path),
            FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS tasks (
            id              TEXT PRIMARY KEY,
            project_id      TEXT NOT NULL,
            title           TEXT NOT NULL,
            description     TEXT,
            status          TEXT NOT NULL DEFAULT 'todo',
            priority        TEXT NOT NULL DEFAULT 'medium',
            due_date        TEXT,
            linked_module   TEXT,
            linked_rel_path TEXT,
            sort_order      REAL NOT NULL DEFAULT 0,
            created_at      TEXT NOT NULL,
            updated_at      TEXT NOT NULL,
            FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
        );
        "#,
    )?;
    // Incremental migration for existing databases missing `projects.tags`.
    let has_tags: bool = {
        let mut stmt = conn.prepare("PRAGMA table_info(projects)")?;
        let mut found = false;
        let cols = stmt.query_map([], |row| row.get::<_, String>(1))?;
        for col in cols {
            if col.as_deref() == Ok("tags") {
                found = true;
                break;
            }
        }
        found
    };
    if !has_tags {
        conn.execute(
            "ALTER TABLE projects ADD COLUMN tags TEXT NOT NULL DEFAULT '[]'",
            [],
        )?;
    }

    // Incremental migration for existing databases missing `external_tools.run_as_admin`.
    let has_run_as_admin: bool = {
        let mut stmt = conn.prepare("PRAGMA table_info(external_tools)")?;
        let mut found = false;
        let cols = stmt.query_map([], |row| row.get::<_, String>(1))?;
        for col in cols {
            if col.as_deref() == Ok("run_as_admin") {
                found = true;
                break;
            }
        }
        found
    };
    if !has_run_as_admin {
        conn.execute(
            "ALTER TABLE external_tools ADD COLUMN run_as_admin INTEGER NOT NULL DEFAULT 0",
            [],
        )?;
    }

    // Incremental migration for existing databases missing `projects.code_scan_mode`.
    let has_code_scan_mode: bool = {
        let mut stmt = conn.prepare("PRAGMA table_info(projects)")?;
        let mut found = false;
        let cols = stmt.query_map([], |row| row.get::<_, String>(1))?;
        for col in cols {
            if col.as_deref() == Ok("code_scan_mode") {
                found = true;
                break;
            }
        }
        found
    };
    if !has_code_scan_mode {
        conn.execute(
            "ALTER TABLE projects ADD COLUMN code_scan_mode TEXT NOT NULL DEFAULT 'auto'",
            [],
        )?;
    }

    // Incremental migration for existing databases missing `code_repos.has_git` / `has_svn`.
    let (has_git_col, has_svn_col): (bool, bool) = {
        let mut stmt = conn.prepare("PRAGMA table_info(code_repos)")?;
        let mut found_git = false;
        let mut found_svn = false;
        let cols = stmt.query_map([], |row| row.get::<_, String>(1))?;
        for col in cols {
            match col.as_deref() {
                Ok("has_git") => found_git = true,
                Ok("has_svn") => found_svn = true,
                _ => {}
            }
        }
        (found_git, found_svn)
    };
    if !has_git_col {
        conn.execute(
            "ALTER TABLE code_repos ADD COLUMN has_git INTEGER NOT NULL DEFAULT 0",
            [],
        )?;
        conn.execute(
            "UPDATE code_repos SET has_git = 1 WHERE vcs_type = 'git'",
            [],
        )?;
    }
    if !has_svn_col {
        conn.execute(
            "ALTER TABLE code_repos ADD COLUMN has_svn INTEGER NOT NULL DEFAULT 0",
            [],
        )?;
        conn.execute(
            "UPDATE code_repos SET has_svn = 1 WHERE vcs_type = 'svn'",
            [],
        )?;
    }

    Ok(())
}

pub fn with_conn<T, F>(state: &DbState, f: F) -> AppResult<T>
where
    F: FnOnce(&Connection) -> AppResult<T>,
{
    let guard = state
        .conn
        .lock()
        .map_err(|_| AppError::InvalidArgument("数据库锁状态异常".into()))?;
    let conn = guard.as_ref().ok_or(AppError::WorkspaceNotInitialized)?;
    f(conn)
}
