use std::path::{Path, PathBuf};

use rusqlite::params;
use serde::Serialize;
use tauri::State;
use uuid::Uuid;

use crate::db::{with_conn, DbState};
use crate::error::{AppError, AppResult};
use crate::models::CodeRepo;
use crate::utils::{hidden_command, is_temp_or_system_file};

#[derive(Debug, Clone, Serialize)]
pub struct VcsFileChange {
    pub status: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RepoStatus {
    pub vcs_type: String,
    pub branch_or_url: String,
    pub changes: Vec<VcsFileChange>,
    pub clean: bool,
    pub has_remote: bool,
    pub remote_name: Option<String>,
    pub remote_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VcsCommit {
    pub hash: String,
    pub short_hash: String,
    pub author: String,
    pub date: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlainFolderCheck {
    pub has_gitignore: bool,
    pub heavy_dirs: Vec<String>,
    pub gitignore_entries: Vec<String>,
    pub has_git_cli: bool,
    pub has_svn_cli: bool,
}

fn get_workspace_root(db: &DbState) -> AppResult<PathBuf> {
    db.workspace_root
        .lock()
        .map_err(|_| AppError::InvalidArgument("工作目录锁状态异常".into()))?
        .clone()
        .ok_or(AppError::WorkspaceNotInitialized)
}

fn resolve_repo_abs(db: &DbState, repo_id: &str) -> AppResult<(CodeRepo, PathBuf)> {
    let (repo, dir_name): (CodeRepo, String) = with_conn(db, |conn| {
        conn.query_row(
            "SELECT r.id, r.project_id, r.name, r.rel_path, r.vcs_type, r.has_git, r.has_svn, r.preferred_tool_id, p.dir_name
             FROM code_repos r
             JOIN projects p ON p.id = r.project_id
             WHERE r.id = ?1",
            [repo_id],
            |row| {
                Ok((
                    CodeRepo {
                        id: row.get(0)?,
                        project_id: row.get(1)?,
                        name: row.get(2)?,
                        rel_path: row.get(3)?,
                        vcs_type: row.get(4)?,
                        has_git: row.get::<_, i64>(5)? != 0,
                        has_svn: row.get::<_, i64>(6)? != 0,
                        preferred_tool_id: row.get(7)?,
                    },
                    row.get(8)?,
                ))
            },
        )
        .map_err(|_| AppError::InvalidArgument("未找到指定的代码仓库".into()))
    })?;

    let abs = get_workspace_root(db)?.join(dir_name).join(&repo.rel_path);
    Ok((repo, abs))
}

const SKIP_SCAN_DIRS: &[&str] = &[
    "node_modules",
    "target",
    "dist",
    "build",
    "__pycache__",
];

const HEAVY_DIRS_CHECK: &[&str] = &[
    "node_modules",
    "target",
    "dist",
    "dist-ssr",
    "build",
    "out",
    "bin",
    "obj",
    "coverage",
    "logs",
    ".idea",
    ".vscode",
    ".apifox",
    ".cache",
    ".codex-tmp",
    ".turbo",
    ".nuxt",
    ".next",
    ".venv",
    "venv",
    "__pycache__",
];

const DEFAULT_IGNORE_PATTERNS: &[&str] = &[
    "node_modules",
    "target",
    "dist",
    "dist-ssr",
    "build",
    ".idea",
    ".vscode",
    ".DS_Store",
    "Thumbs.db",
    "desktop.ini",
    "*.log",
];

fn parse_gitignore_entries(dir: &Path) -> Vec<String> {
    let Ok(content) = std::fs::read_to_string(dir.join(".gitignore")) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('!') {
            continue;
        }
        // Keep simple top-level names/globs compatible with SVN global-ignores & svn:ignore
        let cleaned = trimmed.trim_matches('/').trim();
        if cleaned.is_empty() || cleaned.contains('/') || cleaned.contains('\\') {
            continue;
        }
        if !out.iter().any(|e: &String| e == cleaned) {
            out.push(cleaned.to_string());
        }
    }
    out
}

fn split_ignore_list(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for part in raw.split(|c: char| c.is_whitespace() || c == ',' || c == '，' || c == ';') {
        let cleaned = part.trim().trim_matches('/').trim();
        if cleaned.is_empty() {
            continue;
        }
        if !out.iter().any(|e: &String| e == cleaned) {
            out.push(cleaned.to_string());
        }
    }
    out
}

fn normalize_svn_ignores(raw: &str) -> String {
    split_ignore_list(raw).join(" ")
}

fn has_nested_vcs_repo(dir: &Path, depth: usize) -> bool {
    if depth > 2 || !dir.is_dir() {
        return false;
    }
    if dir.join(".git").exists() || dir.join(".svn").exists() {
        return true;
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.is_dir() {
                let dname = entry.file_name().to_string_lossy().to_string();
                if dname.starts_with('.') || SKIP_SCAN_DIRS.contains(&dname.as_str()) {
                    continue;
                }
                if has_nested_vcs_repo(&path, depth + 1) {
                    return true;
                }
            }
        }
    }
    false
}

fn detect_dir_vcs_flags(dir: &Path) -> (bool, bool) {
    (dir.join(".git").exists(), dir.join(".svn").exists())
}

fn choose_active_vcs(has_git: bool, has_svn: bool, prev_vcs_type: Option<&str>) -> String {
    match (has_git, has_svn) {
        (true, true) => match prev_vcs_type {
            Some("svn") => "svn".to_string(),
            _ => "git".to_string(),
        },
        (true, false) => "git".to_string(),
        (false, true) => "svn".to_string(),
        (false, false) => "none".to_string(),
    }
}

fn discover_repos(
    base: &Path,
    current: &Path,
    depth: usize,
    out: &mut Vec<(String, String, bool, bool)>,
) {
    if depth > 2 || !current.is_dir() {
        return;
    }

    let (is_git, is_svn) = detect_dir_vcs_flags(current);
    if is_git || is_svn {
        let rel = current
            .strip_prefix(base)
            .unwrap_or(current)
            .to_string_lossy()
            .replace('\\', "/");
        let name = current
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "repo".into());
        out.push((name, rel, is_git, is_svn));
        // Don't recurse inside a discovered git/svn repo root
        return;
    }

    if let Ok(entries) = std::fs::read_dir(current) {
        let mut subdirs: Vec<PathBuf> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        subdirs.sort_by(|a, b| {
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

        for path in subdirs {
            let dname = path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            if dname.starts_with('.') || SKIP_SCAN_DIRS.contains(&dname.as_str()) {
                continue;
            }
            if depth == 0 && !has_nested_vcs_repo(&path, 0) {
                let rel = path
                    .strip_prefix(base)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((dname, rel, false, false));
                continue;
            }
            discover_repos(base, &path, depth + 1, out);
        }
    }
}

const PROJECT_MARKER_FILES: &[&str] = &[
    "package.json",
    "pnpm-workspace.yaml",
    "tsconfig.json",
    "index.html",
    "cargo.toml",
    "pyproject.toml",
    "requirements.txt",
    "setup.py",
    "pipfile",
    "manage.py",
    "go.mod",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "settings.gradle",
    "settings.gradle.kts",
    "composer.json",
    "gemfile",
    "pubspec.yaml",
    "package.swift",
    "mix.exs",
    "cmakelists.txt",
    "makefile",
    "dockerfile",
    "docker-compose.yml",
    "docker-compose.yaml",
    ".gitignore",
];

fn is_project_marker_file(file_name: &str) -> bool {
    let lower = file_name.to_lowercase();
    if PROJECT_MARKER_FILES.contains(&lower.as_str()) {
        return true;
    }
    lower.ends_with(".sln")
        || lower.ends_with(".slnx")
        || lower.ends_with(".csproj")
        || lower.ends_with(".fsproj")
        || lower.ends_with(".vbproj")
        || lower.starts_with("vite.config.")
        || lower.starts_with("next.config.")
        || lower.starts_with("nuxt.config.")
}

fn code_dir_vcs_type(code_dir: &Path) -> &'static str {
    if code_dir.join(".git").exists() {
        "git"
    } else if code_dir.join(".svn").exists() {
        "svn"
    } else {
        "none"
    }
}

fn should_treat_code_dir_as_root(code_dir: &Path) -> bool {
    if code_dir_vcs_type(code_dir) != "none" {
        return true;
    }
    let Ok(entries) = std::fs::read_dir(code_dir) else {
        return false;
    };

    let mut has_marker = false;
    let mut has_visible_subdir = false;

    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if name.starts_with('.') || SKIP_SCAN_DIRS.contains(&name.as_str()) {
                continue;
            }
            if has_nested_vcs_repo(&path, 0) {
                return false;
            }
            has_visible_subdir = true;
        } else if !is_temp_or_system_file(&name) && is_project_marker_file(&name) {
            has_marker = true;
        }
    }

    has_marker || !has_visible_subdir
}

fn scan_code_dir(
    project_dir: &Path,
    code_dir: &Path,
    code_folder: &str,
    mode: &str,
) -> Vec<(String, String, bool, bool)> {
    let root_entry = || {
        let (has_git, has_svn) = detect_dir_vcs_flags(code_dir);
        let rel = code_dir
            .strip_prefix(project_dir)
            .unwrap_or(code_dir)
            .to_string_lossy()
            .replace('\\', "/");
        let name = code_dir
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| code_folder.to_string());
        vec![(name, rel, has_git, has_svn)]
    };

    match mode {
        "root" => root_entry(),
        "multi" => {
            let mut discovered = Vec::new();
            discover_repos(project_dir, code_dir, 0, &mut discovered);
            discovered
        }
        _ => {
            // "auto"
            if should_treat_code_dir_as_root(code_dir) {
                root_entry()
            } else {
                let mut discovered = Vec::new();
                discover_repos(project_dir, code_dir, 0, &mut discovered);
                discovered
            }
        }
    }
}

fn scan_repos_inner(project_id: &str, db: &DbState) -> AppResult<Vec<CodeRepo>> {
    let root = get_workspace_root(db)?;
    let (dir_name, code_folder, scan_mode): (String, String, String) = with_conn(db, |conn| {
        conn.query_row(
            "SELECT p.dir_name, COALESCE(m.folder_name, '01_code'), COALESCE(p.code_scan_mode, 'auto')
             FROM projects p
             LEFT JOIN project_modules m ON m.project_id = p.id AND m.module_key = 'code'
             WHERE p.id = ?1",
            [project_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .map_err(|_| AppError::InvalidArgument("未找到指定项目".into()))
    })?;

    let project_dir = root.join(&dir_name);
    let code_dir = project_dir.join(&code_folder);
    if !code_dir.is_dir() {
        return Ok(Vec::new());
    }

    let discovered = scan_code_dir(&project_dir, &code_dir, &code_folder, &scan_mode);

    with_conn(db, |conn| {
        // Keep existing id, preferred_tool_id, and active vcs_type choice by rel_path
        let mut existing =
            std::collections::HashMap::<String, (String, Option<String>, String)>::new();
        let mut stmt = conn.prepare(
            "SELECT id, rel_path, preferred_tool_id, vcs_type FROM code_repos WHERE project_id = ?1",
        )?;
        let rows = stmt.query_map([project_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?;
        for r in rows {
            let (id, rel, pref, prev_vcs) = r?;
            existing.insert(rel, (id, pref, prev_vcs));
        }

        conn.execute("DELETE FROM code_repos WHERE project_id = ?1", [project_id])?;

        let mut result = Vec::new();
        for (name, rel_path, has_git, has_svn) in discovered {
            let (id, preferred_tool_id, prev_vcs) = existing
                .remove(&rel_path)
                .map(|(id, pref, prev)| (id, pref, Some(prev)))
                .unwrap_or_else(|| (Uuid::new_v4().to_string(), None, None));
            let vcs_type = choose_active_vcs(has_git, has_svn, prev_vcs.as_deref());

            conn.execute(
                "INSERT INTO code_repos (id, project_id, name, rel_path, vcs_type, has_git, has_svn, preferred_tool_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    id,
                    project_id,
                    name,
                    rel_path,
                    vcs_type,
                    if has_git { 1 } else { 0 },
                    if has_svn { 1 } else { 0 },
                    preferred_tool_id
                ],
            )?;
            result.push(CodeRepo {
                id,
                project_id: project_id.to_string(),
                name,
                rel_path,
                vcs_type,
                has_git,
                has_svn,
                preferred_tool_id,
            });
        }
        Ok(result)
    })
}

#[tauri::command]
pub fn scan_repos(project_id: String, db: State<'_, DbState>) -> AppResult<Vec<CodeRepo>> {
    scan_repos_inner(&project_id, &db)
}

#[tauri::command]
pub fn set_code_scan_mode(
    project_id: String,
    mode: String,
    db: State<'_, DbState>,
) -> AppResult<Vec<CodeRepo>> {
    if !matches!(mode.as_str(), "auto" | "root" | "multi") {
        return Err(AppError::InvalidArgument(
            "代码目录模式仅支持 auto / root / multi".into(),
        ));
    }
    with_conn(&db, |conn| {
        conn.execute(
            "UPDATE projects SET code_scan_mode = ?1 WHERE id = ?2",
            params![mode, project_id],
        )?;
        Ok(())
    })?;
    scan_repos_inner(&project_id, &db)
}

pub fn parse_git_status(output: &str) -> RepoStatus {
    let mut branch = String::new();
    let mut changes = Vec::new();
    for line in output.lines() {
        if let Some(rest) = line.strip_prefix("## ") {
            branch = rest.split("...").next().unwrap_or(rest).trim().to_string();
            continue;
        }
        if line.len() >= 3 {
            let code = line[..2].trim();
            let path = line[3..].trim().to_string();
            if !path.is_empty() {
                let status = if code == "??" {
                    "?".to_string()
                } else {
                    code.chars().next().unwrap_or('M').to_string()
                };
                changes.push(VcsFileChange { status, path });
            }
        }
    }
    let clean = changes.is_empty();
    RepoStatus {
        vcs_type: "git".into(),
        branch_or_url: if branch.is_empty() {
            "HEAD".into()
        } else {
            branch
        },
        changes,
        clean,
        has_remote: false,
        remote_name: None,
        remote_url: None,
    }
}

pub fn parse_git_log(output: &str) -> Vec<VcsCommit> {
    output
        .lines()
        .filter_map(|line| {
            let parts: Vec<&str> = line.split('\x1f').collect();
            if parts.len() >= 5 {
                Some(VcsCommit {
                    hash: parts[0].to_string(),
                    short_hash: parts[1].to_string(),
                    author: parts[2].to_string(),
                    date: parts[3].to_string(),
                    message: parts[4].to_string(),
                })
            } else {
                None
            }
        })
        .collect()
}

pub fn parse_svn_status_xml(xml: &str) -> AppResult<Vec<VcsFileChange>> {
    let doc = roxmltree::Document::parse(xml)
        .map_err(|e| AppError::InvalidArgument(format!("解析 SVN 状态 XML 失败: {e}")))?;
    let mut changes = Vec::new();
    for entry in doc.descendants().filter(|n| n.has_tag_name("entry")) {
        let path = entry.attribute("path").unwrap_or("").to_string();
        let item_status = entry
            .children()
            .find(|n| n.has_tag_name("wc-status"))
            .and_then(|n| n.attribute("item"))
            .unwrap_or("modified");
        let code = match item_status {
            "added" => "A",
            "deleted" => "D",
            "unversioned" => "?",
            "conflicted" => "C",
            "missing" => "!",
            _ => "M",
        };
        if !path.is_empty() {
            changes.push(VcsFileChange {
                status: code.into(),
                path,
            });
        }
    }
    Ok(changes)
}

pub fn parse_svn_log_xml(xml: &str) -> AppResult<Vec<VcsCommit>> {
    let doc = roxmltree::Document::parse(xml)
        .map_err(|e| AppError::InvalidArgument(format!("解析 SVN 日志 XML 失败: {e}")))?;
    let mut commits = Vec::new();
    for entry in doc.descendants().filter(|n| n.has_tag_name("logentry")) {
        let rev = entry.attribute("revision").unwrap_or("").to_string();
        let author = entry
            .children()
            .find(|n| n.has_tag_name("author"))
            .and_then(|n| n.text())
            .unwrap_or("")
            .to_string();
        let date = entry
            .children()
            .find(|n| n.has_tag_name("date"))
            .and_then(|n| n.text())
            .map(|d| d.chars().take(10).collect::<String>())
            .unwrap_or_default();
        let message = entry
            .children()
            .find(|n| n.has_tag_name("msg"))
            .and_then(|n| n.text())
            .unwrap_or("")
            .trim()
            .to_string();
        commits.push(VcsCommit {
            short_hash: format!("r{rev}"),
            hash: rev,
            author,
            date,
            message,
        });
    }
    Ok(commits)
}

#[tauri::command]
pub fn get_repo_status(repo_id: String, db: State<'_, DbState>) -> AppResult<RepoStatus> {
    let (repo, abs_path) = resolve_repo_abs(&db, &repo_id)?;
    if !abs_path.is_dir() {
        return Err(AppError::InvalidArgument("仓库目录已不存在".into()));
    }

    if repo.vcs_type == "none" {
        return Ok(RepoStatus {
            vcs_type: "none".into(),
            branch_or_url: String::new(),
            changes: Vec::new(),
            clean: true,
            has_remote: false,
            remote_name: None,
            remote_url: None,
        });
    }

    if repo.vcs_type == "git" {
        let output = hidden_command("git")
            .env("GIT_TERMINAL_PROMPT", "0")
            .args(["-c", "core.quotepath=false", "status", "--porcelain", "-b"])
            .current_dir(&abs_path)
            .output()
            .map_err(|_| AppError::InvalidArgument("未检测到 git 命令行工具".into()))?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(AppError::InvalidArgument(format!("git status 失败: {err}")));
        }
        let mut status = parse_git_status(&String::from_utf8_lossy(&output.stdout));
        let (remote_name, remote_url) = detect_git_remote(&abs_path);
        status.has_remote = remote_url.is_some();
        status.remote_name = remote_name;
        status.remote_url = remote_url;
        Ok(status)
    } else {
        // SVN info for URL
        let info_out = hidden_command("svn")
            .args(["info", "--xml", "--non-interactive"])
            .current_dir(&abs_path)
            .output()
            .map_err(|_| {
                AppError::InvalidArgument(
                    "未检测到 svn.exe 命令行工具（TortoiseSVN 安装时需勾选 command line client tools）"
                        .into(),
                )
            })?;
        let mut branch_or_url = "SVN".to_string();
        if info_out.status.success() {
            let xml = String::from_utf8_lossy(&info_out.stdout);
            if let Ok(doc) = roxmltree::Document::parse(&xml) {
                if let Some(u) = doc
                    .descendants()
                    .find(|n| n.has_tag_name("url"))
                    .and_then(|n| n.text())
                {
                    branch_or_url = u.to_string();
                }
            }
        }

        let status_out = hidden_command("svn")
            .args(["status", "--xml", "--non-interactive"])
            .current_dir(&abs_path)
            .output()
            .map_err(|_| AppError::InvalidArgument("未检测到 svn.exe 命令行工具".into()))?;
        if !status_out.status.success() {
            let err = String::from_utf8_lossy(&status_out.stderr);
            return Err(AppError::InvalidArgument(format!("svn status 失败: {err}")));
        }
        let changes = parse_svn_status_xml(&String::from_utf8_lossy(&status_out.stdout))?;
        let clean = changes.is_empty();
        let has_remote = !branch_or_url.is_empty() && branch_or_url != "SVN";
        Ok(RepoStatus {
            vcs_type: "svn".into(),
            remote_name: if has_remote { Some("svn".into()) } else { None },
            remote_url: if has_remote {
                Some(branch_or_url.clone())
            } else {
                None
            },
            has_remote,
            branch_or_url,
            changes,
            clean,
        })
    }
}

#[tauri::command]
pub fn get_repo_log(
    repo_id: String,
    limit: Option<usize>,
    db: State<'_, DbState>,
) -> AppResult<Vec<VcsCommit>> {
    let (repo, abs_path) = resolve_repo_abs(&db, &repo_id)?;
    let lim = limit.unwrap_or(30).clamp(1, 100);

    if repo.vcs_type == "none" {
        return Ok(Vec::new());
    }

    if repo.vcs_type == "git" {
        let output = hidden_command("git")
            .env("GIT_TERMINAL_PROMPT", "0")
            .args([
                "-c",
                "core.quotepath=false",
                "log",
                &format!("-n{lim}"),
                "--pretty=format:%H%x1f%h%x1f%an%x1f%ad%x1f%s",
                "--date=short",
            ])
            .current_dir(&abs_path)
            .output()
            .map_err(|_| AppError::InvalidArgument("未检测到 git 命令行工具".into()))?;
        if !output.status.success() {
            // Newly initialized empty repo has no commits yet
            let stderr = String::from_utf8_lossy(&output.stderr);
            if stderr.contains("does not have any commits") || stderr.contains("bad default revision") {
                return Ok(Vec::new());
            }
            return Err(AppError::InvalidArgument(format!("git log 失败: {stderr}")));
        }
        Ok(parse_git_log(&String::from_utf8_lossy(&output.stdout)))
    } else {
        let output = hidden_command("svn")
            .args(["log", "--xml", "--non-interactive", "-l", &lim.to_string()])
            .current_dir(&abs_path)
            .output()
            .map_err(|_| AppError::InvalidArgument("未检测到 svn.exe 命令行工具".into()))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(AppError::InvalidArgument(format!("svn log 失败: {stderr}")));
        }
        parse_svn_log_xml(&String::from_utf8_lossy(&output.stdout))
    }
}

#[tauri::command]
pub fn set_repo_preferred_tool(
    repo_id: String,
    tool_id: Option<String>,
    db: State<'_, DbState>,
) -> AppResult<()> {
    with_conn(&db, |conn| {
        conn.execute(
            "UPDATE code_repos SET preferred_tool_id = ?1 WHERE id = ?2",
            params![tool_id, repo_id],
        )?;
        Ok(())
    })
}

#[tauri::command]
pub fn set_repo_active_vcs(
    repo_id: String,
    vcs_type: String,
    db: State<'_, DbState>,
) -> AppResult<CodeRepo> {
    if !matches!(vcs_type.as_str(), "git" | "svn") {
        return Err(AppError::InvalidArgument("仅支持切换为 git 或 svn".into()));
    }
    let (mut repo, abs_path) = resolve_repo_abs(&db, &repo_id)?;
    if !abs_path.is_dir() {
        return Err(AppError::InvalidArgument("仓库目录已不存在".into()));
    }
    let (has_git, has_svn) = detect_dir_vcs_flags(&abs_path);
    if vcs_type == "git" && !has_git {
        return Err(AppError::InvalidArgument("当前目录不存在 .git 仓库".into()));
    }
    if vcs_type == "svn" && !has_svn {
        return Err(AppError::InvalidArgument("当前目录不存在 .svn 工作副本".into()));
    }

    with_conn(&db, |conn| {
        conn.execute(
            "UPDATE code_repos SET vcs_type = ?1, has_git = ?2, has_svn = ?3 WHERE id = ?4",
            params![
                vcs_type,
                if has_git { 1 } else { 0 },
                if has_svn { 1 } else { 0 },
                repo.id
            ],
        )?;
        Ok(())
    })?;

    repo.vcs_type = vcs_type;
    repo.has_git = has_git;
    repo.has_svn = has_svn;
    Ok(repo)
}

fn format_command_output(stdout: &[u8], stderr: &[u8], fallback: &str) -> String {
    let out = String::from_utf8_lossy(stdout).trim().to_string();
    let err = String::from_utf8_lossy(stderr).trim().to_string();
    if !out.is_empty() {
        out
    } else if !err.is_empty() {
        err
    } else {
        fallback.to_string()
    }
}

fn check_cli_available(bin: &str) -> bool {
    hidden_command(bin)
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn validate_svn_url(url: &str) -> AppResult<String> {
    let trimmed = url.trim().trim_end_matches('/');
    let lower = trimmed.to_lowercase();
    let valid_scheme = ["http://", "https://", "svn://", "svn+ssh://", "file://"]
        .iter()
        .any(|s| lower.starts_with(s));
    if trimmed.is_empty() || !valid_scheme {
        return Err(AppError::InvalidArgument(
            "请输入有效的 SVN 仓库地址（支持 http://、https://、svn://、svn+ssh://、file://）"
                .into(),
        ));
    }
    Ok(trimmed.to_string())
}

fn append_svn_auth_args(
    cmd: &mut std::process::Command,
    username: &Option<String>,
    password: &Option<String>,
) {
    if let Some(u) = username.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        cmd.args(["--username", u]);
    }
    if let Some(p) = password.as_deref().filter(|s| !s.is_empty()) {
        cmd.args(["--password", p]);
    }
}

#[tauri::command]
pub fn inspect_plain_folder(
    repo_id: String,
    db: State<'_, DbState>,
) -> AppResult<PlainFolderCheck> {
    let (_repo, abs_path) = resolve_repo_abs(&db, &repo_id)?;
    if !abs_path.is_dir() {
        return Err(AppError::InvalidArgument("目录已不存在".into()));
    }
    let has_gitignore = abs_path.join(".gitignore").exists();
    let gitignore_entries = parse_gitignore_entries(&abs_path);
    let mut heavy_dirs: Vec<String> = HEAVY_DIRS_CHECK
        .iter()
        .filter(|name| abs_path.join(name).exists())
        .map(|s| s.to_string())
        .collect();
    // Also detect common stray temp/log files at the root level
    for name in [".env.local", "npm-debug.log", "Thumbs.db", "desktop.ini", ".DS_Store"] {
        if abs_path.join(name).exists() && !heavy_dirs.iter().any(|d| d == name) {
            heavy_dirs.push(name.to_string());
        }
    }
    let has_git_cli = check_cli_available("git");
    let has_svn_cli = check_cli_available("svn");

    Ok(PlainFolderCheck {
        has_gitignore,
        heavy_dirs,
        gitignore_entries,
        has_git_cli,
        has_svn_cli,
    })
}

#[tauri::command]
pub fn vcs_init_git(
    repo_id: String,
    initial_commit: Option<bool>,
    commit_message: Option<String>,
    create_gitignore: Option<bool>,
    gitignore_content: Option<String>,
    db: State<'_, DbState>,
) -> AppResult<String> {
    let (repo, abs_path) = resolve_repo_abs(&db, &repo_id)?;
    if !abs_path.is_dir() {
        return Err(AppError::InvalidArgument("目录已不存在".into()));
    }
    if abs_path.join(".git").exists() {
        with_conn(&db, |conn| {
            conn.execute(
                "UPDATE code_repos SET vcs_type = 'git', has_git = 1 WHERE id = ?1",
                [&repo.id],
            )?;
            Ok(())
        })?;
        return Ok("目录已是 Git 仓库，已同步状态".into());
    }
    if abs_path.join(".svn").exists() {
        return Err(AppError::InvalidArgument(
            "该目录已关联 SVN 工作副本，请勿混用 Git 初始化".into(),
        ));
    }

    let init_out = hidden_command("git")
        .env("GIT_TERMINAL_PROMPT", "0")
        .arg("init")
        .current_dir(&abs_path)
        .output()
        .map_err(|_| AppError::InvalidArgument("未检测到 git 命令行工具".into()))?;
    if !init_out.status.success() {
        let msg = format_command_output(&init_out.stdout, &init_out.stderr, "git init 失败");
        return Err(AppError::InvalidArgument(format!("git init 失败：{msg}")));
    }

    with_conn(&db, |conn| {
        conn.execute(
            "UPDATE code_repos SET vcs_type = 'git', has_git = 1 WHERE id = ?1",
            [&repo.id],
        )?;
        Ok(())
    })?;

    // Optionally create .gitignore before initial add/commit
    if create_gitignore.unwrap_or(false) && !abs_path.join(".gitignore").exists() {
        let items = gitignore_content
            .as_deref()
            .map(split_ignore_list)
            .filter(|list| !list.is_empty())
            .unwrap_or_else(|| {
                DEFAULT_IGNORE_PATTERNS
                    .iter()
                    .map(|s| s.to_string())
                    .collect()
            });
        let content = format!("{}\n", items.join("\n"));
        std::fs::write(abs_path.join(".gitignore"), content)?;
    }

    if initial_commit.unwrap_or(false) {
        let msg = commit_message
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("chore: initial commit");

        let add_out = hidden_command("git")
            .env("GIT_TERMINAL_PROMPT", "0")
            .args(["add", "-A"])
            .current_dir(&abs_path)
            .output()
            .map_err(|_| AppError::InvalidArgument("Git 已初始化，但执行 git add 失败".into()))?;
        if !add_out.status.success() {
            let err = format_command_output(&add_out.stdout, &add_out.stderr, "git add 失败");
            return Ok(format!("Git 仓库已初始化，但暂存文件失败：{err}"));
        }

        let commit_out = hidden_command("git")
            .env("GIT_TERMINAL_PROMPT", "0")
            .args(["-c", "core.quotepath=false", "commit", "-m", msg])
            .current_dir(&abs_path)
            .output()
            .map_err(|_| AppError::InvalidArgument("Git 已初始化，但执行 git commit 失败".into()))?;
        if !commit_out.status.success() {
            let err =
                format_command_output(&commit_out.stdout, &commit_out.stderr, "git commit 失败");
            return Ok(format!("Git 仓库已初始化，但首次提交失败：{err}"));
        }
        return Ok("已完成 Git 初始化并创建首次提交".into());
    }

    Ok("已完成 Git 初始化".into())
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub fn vcs_import_svn(
    repo_id: String,
    url: String,
    mode: String, // "import_and_checkout" | "checkout_only"
    message: Option<String>,
    ignores: Option<String>,
    write_svn_ignore: Option<bool>,
    username: Option<String>,
    password: Option<String>,
    db: State<'_, DbState>,
) -> AppResult<String> {
    let valid_url = validate_svn_url(&url)?;
    let (repo, abs_path) = resolve_repo_abs(&db, &repo_id)?;
    if !abs_path.is_dir() {
        return Err(AppError::InvalidArgument("目录已不存在".into()));
    }
    if abs_path.join(".svn").exists() {
        with_conn(&db, |conn| {
            conn.execute(
                "UPDATE code_repos SET vcs_type = 'svn', has_svn = 1 WHERE id = ?1",
                [&repo.id],
            )?;
            Ok(())
        })?;
        return Ok("目录已是 SVN 工作副本，已同步状态".into());
    }
    if abs_path.join(".git").exists() {
        return Err(AppError::InvalidArgument(
            "该目录已是 Git 仓库，请勿混用 SVN 初始化".into(),
        ));
    }

    let svn_missing_msg =
        "未检测到 svn.exe 命令行工具（TortoiseSVN 安装时需勾选 command line client tools）";

    if mode != "checkout_only" {
        let msg = message
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Initial import");
        let ignore_str = ignores
            .as_deref()
            .map(normalize_svn_ignores)
            .unwrap_or_default();

        let mut import_cmd = hidden_command("svn");
        import_cmd.args(["import", "--non-interactive", "-m", msg]);
        if !ignore_str.is_empty() {
            import_cmd.args([
                "--config-option",
                &format!("config:miscellany:global-ignores={ignore_str}"),
            ]);
        }
        append_svn_auth_args(&mut import_cmd, &username, &password);
        import_cmd.arg(&abs_path).arg(&valid_url);

        let import_out = import_cmd
            .output()
            .map_err(|_| AppError::InvalidArgument(svn_missing_msg.into()))?;
        if !import_out.status.success() {
            let err = format_command_output(&import_out.stdout, &import_out.stderr, "导入失败");
            return Err(AppError::InvalidArgument(format!("svn import 失败：{err}")));
        }
    }

    // Bind local folder in-place as a real .svn working copy without removing local files
    let mut co_cmd = hidden_command("svn");
    co_cmd.args(["checkout", "--force", "--non-interactive"]);
    append_svn_auth_args(&mut co_cmd, &username, &password);
    co_cmd.arg(&valid_url).arg(&abs_path);

    let co_out = co_cmd
        .output()
        .map_err(|_| AppError::InvalidArgument(svn_missing_msg.into()))?;
    if !co_out.status.success() {
        let err = format_command_output(&co_out.stdout, &co_out.stderr, "检出关联失败");
        return Err(AppError::InvalidArgument(if mode != "checkout_only" {
            format!("已上传到 SVN，但本地转为工作副本失败（svn checkout --force）：{err}")
        } else {
            format!("svn checkout --force 失败：{err}")
        }));
    }

    with_conn(&db, |conn| {
        conn.execute(
            "UPDATE code_repos SET vcs_type = 'svn', has_svn = 1 WHERE id = ?1",
            [&repo.id],
        )?;
        Ok(())
    })?;

    // Optionally apply svn:ignore property on the working copy root so TortoiseSVN/svn status stay clean
    let mut ignore_note = String::new();
    if write_svn_ignore.unwrap_or(false) {
        let items = ignores
            .as_deref()
            .map(split_ignore_list)
            .unwrap_or_default();
        if !items.is_empty() {
            let tmp_file = std::env::temp_dir()
                .join(format!("ph_svn_ignore_{}.txt", Uuid::new_v4()));
            if std::fs::write(&tmp_file, format!("{}\n", items.join("\n"))).is_ok() {
                let mut prop_cmd = hidden_command("svn");
                prop_cmd.args([
                    "propset",
                    "svn:ignore",
                    "-F",
                    &tmp_file.to_string_lossy(),
                    &abs_path.to_string_lossy(),
                    "--non-interactive",
                ]);
                append_svn_auth_args(&mut prop_cmd, &username, &password);
                match prop_cmd.output() {
                    Ok(out) if out.status.success() => {
                        ignore_note = format!("，并已写入 svn:ignore（{} 项）", items.len());
                    }
                    Ok(out) => {
                        let err = format_command_output(&out.stdout, &out.stderr, "设置失败");
                        ignore_note = format!("（svn:ignore 写入未完成：{err}）");
                    }
                    Err(_) => {}
                }
                let _ = std::fs::remove_file(&tmp_file);
            }
        }
    }

    if mode != "checkout_only" {
        Ok(format!("已上传到 SVN 并将本地目录转为工作副本{ignore_note}"))
    } else {
        Ok(format!(
            "已关联 SVN 仓库为本地工作副本{ignore_note}"
        ))
    }
}

fn detect_git_remote(abs_path: &Path) -> (Option<String>, Option<String>) {
    // Prefer `origin`; fall back to the first configured remote.
    let remotes_out = match hidden_command("git")
        .env("GIT_TERMINAL_PROMPT", "0")
        .arg("remote")
        .current_dir(abs_path)
        .output()
    {
        Ok(o) if o.status.success() => o,
        _ => return (None, None),
    };
    let remotes: Vec<String> = String::from_utf8_lossy(&remotes_out.stdout)
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    let target = if remotes.iter().any(|r| r == "origin") {
        Some("origin".to_string())
    } else {
        remotes.into_iter().next()
    };
    let Some(name) = target else {
        return (None, None);
    };
    let url = hidden_command("git")
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["remote", "get-url", &name])
        .current_dir(abs_path)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|u| !u.is_empty());
    (Some(name), url)
}

fn validate_git_remote_url(url: &str) -> AppResult<String> {
    let trimmed = url.trim();
    let lower = trimmed.to_lowercase();
    let ok = ["https://", "http://", "git@", "ssh://", "file://"]
        .iter()
        .any(|p| lower.starts_with(p));
    if !ok {
        return Err(AppError::InvalidArgument(
            "请输入有效的 Git 远端地址（支持 https://、http://、git@、ssh://、file://）".into(),
        ));
    }
    Ok(trimmed.to_string())
}

#[tauri::command]
pub fn vcs_set_remote(
    repo_id: String,
    name: Option<String>,
    url: String,
    db: State<'_, DbState>,
) -> AppResult<String> {
    let (repo, abs_path) = resolve_repo_abs(&db, &repo_id)?;
    if repo.vcs_type != "git" {
        return Err(AppError::InvalidArgument("仅 Git 仓库支持配置远端地址".into()));
    }
    let remote_name = name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("origin");
    if !remote_name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return Err(AppError::InvalidArgument("远端名称仅支持字母、数字、下划线和连字符".into()));
    }

    let trimmed_url = url.trim();
    if trimmed_url.is_empty() {
        let out = hidden_command("git")
            .env("GIT_TERMINAL_PROMPT", "0")
            .args(["remote", "remove", remote_name])
            .current_dir(&abs_path)
            .output()
            .map_err(|_| AppError::InvalidArgument("未检测到 git 命令行工具".into()))?;
        if !out.status.success() {
            let msg = format_command_output(&out.stdout, &out.stderr, "移除失败");
            return Err(AppError::InvalidArgument(format!("移除远端失败：{msg}")));
        }
        return Ok(format!("已移除远端 {remote_name}"));
    }

    let valid_url = validate_git_remote_url(trimmed_url)?;
    let exists = hidden_command("git")
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["remote", "get-url", remote_name])
        .current_dir(&abs_path)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    let subcmd = if exists { "set-url" } else { "add" };
    let out = hidden_command("git")
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["remote", subcmd, remote_name, &valid_url])
        .current_dir(&abs_path)
        .output()
        .map_err(|_| AppError::InvalidArgument("未检测到 git 命令行工具".into()))?;
    if !out.status.success() {
        let msg = format_command_output(&out.stdout, &out.stderr, "配置失败");
        return Err(AppError::InvalidArgument(format!("配置远端失败：{msg}")));
    }
    Ok(format!("已绑定远端 {remote_name}"))
}

#[tauri::command]
pub fn vcs_push_repo(repo_id: String, db: State<'_, DbState>) -> AppResult<String> {
    let (repo, abs_path) = resolve_repo_abs(&db, &repo_id)?;
    if repo.vcs_type != "git" {
        return Err(AppError::InvalidArgument("仅 Git 仓库支持推送操作".into()));
    }
    let (remote_name, remote_url) = detect_git_remote(&abs_path);
    let Some(remote) = remote_name.filter(|_| remote_url.is_some()) else {
        return Err(AppError::InvalidArgument("尚未配置远端仓库，请先点击「配置远端」".into()));
    };

    let has_upstream = hidden_command("git")
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"])
        .current_dir(&abs_path)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    let out = if has_upstream {
        hidden_command("git")
            .env("GIT_TERMINAL_PROMPT", "0")
            .args(["-c", "core.quotepath=false", "push"])
            .current_dir(&abs_path)
            .output()
    } else {
        let branch = hidden_command("git")
            .env("GIT_TERMINAL_PROMPT", "0")
            .args(["branch", "--show-current"])
            .current_dir(&abs_path)
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|b| !b.is_empty())
            .unwrap_or_else(|| "HEAD".into());
        hidden_command("git")
            .env("GIT_TERMINAL_PROMPT", "0")
            .args(["-c", "core.quotepath=false", "push", "-u", &remote, &branch])
            .current_dir(&abs_path)
            .output()
    }
    .map_err(|_| AppError::InvalidArgument("未检测到 git 命令行工具".into()))?;

    if !out.status.success() {
        let msg = format_command_output(&out.stdout, &out.stderr, "推送失败");
        return Err(AppError::InvalidArgument(format!("git push 失败：{msg}")));
    }
    Ok(format_command_output(
        &out.stdout,
        &out.stderr,
        "已推送到远端",
    ))
}

#[tauri::command]
pub fn vcs_update_repo(repo_id: String, db: State<'_, DbState>) -> AppResult<String> {
    let (repo, abs_path) = resolve_repo_abs(&db, &repo_id)?;
    if !abs_path.is_dir() {
        return Err(AppError::InvalidArgument("仓库目录已不存在".into()));
    }

    if repo.vcs_type == "git" {
        let output = hidden_command("git")
            .env("GIT_TERMINAL_PROMPT", "0")
            .args(["-c", "core.quotepath=false", "pull"])
            .current_dir(&abs_path)
            .output()
            .map_err(|_| AppError::InvalidArgument("未检测到 git 命令行工具".into()))?;
        if !output.status.success() {
            let msg = format_command_output(&output.stdout, &output.stderr, "拉取失败");
            return Err(AppError::InvalidArgument(format!("git pull 失败：{msg}")));
        }
        Ok(format_command_output(
            &output.stdout,
            &output.stderr,
            "已更新到最新",
        ))
    } else {
        let output = hidden_command("svn")
            .args(["update", "--non-interactive"])
            .current_dir(&abs_path)
            .output()
            .map_err(|_| {
                AppError::InvalidArgument(
                    "未检测到 svn.exe 命令行工具（TortoiseSVN 安装时需勾选 command line client tools）"
                        .into(),
                )
            })?;
        if !output.status.success() {
            let msg = format_command_output(&output.stdout, &output.stderr, "更新失败");
            return Err(AppError::InvalidArgument(format!("svn update 失败：{msg}")));
        }
        Ok(format_command_output(
            &output.stdout,
            &output.stderr,
            "SVN 已更新到最新",
        ))
    }
}

#[tauri::command]
pub fn vcs_commit_repo(
    repo_id: String,
    message: String,
    db: State<'_, DbState>,
) -> AppResult<String> {
    let trimmed = message.trim();
    if trimmed.is_empty() {
        return Err(AppError::InvalidArgument("提交说明不能为空".into()));
    }
    let (repo, abs_path) = resolve_repo_abs(&db, &repo_id)?;
    if !abs_path.is_dir() {
        return Err(AppError::InvalidArgument("仓库目录已不存在".into()));
    }

    if repo.vcs_type == "git" {
        let mut add_cmd = hidden_command("git");
        add_cmd.env("GIT_TERMINAL_PROMPT", "0");
        if abs_path.join(".svn").exists() {
            // Avoid accidentally staging .svn metadata when dual VCS coexists
            add_cmd.args(["add", "-A", "--", ".", ":(exclude).svn"]);
        } else {
            add_cmd.args(["add", "-A"]);
        }
        let add_out = add_cmd
            .current_dir(&abs_path)
            .output()
            .map_err(|_| AppError::InvalidArgument("未检测到 git 命令行工具".into()))?;
        if !add_out.status.success() {
            let msg = format_command_output(&add_out.stdout, &add_out.stderr, "暂存失败");
            return Err(AppError::InvalidArgument(format!("git add 失败：{msg}")));
        }

        let commit_out = hidden_command("git")
            .env("GIT_TERMINAL_PROMPT", "0")
            .args(["-c", "core.quotepath=false", "commit", "-m", trimmed])
            .current_dir(&abs_path)
            .output()
            .map_err(|_| AppError::InvalidArgument("未检测到 git 命令行工具".into()))?;
        if !commit_out.status.success() {
            let msg = format_command_output(&commit_out.stdout, &commit_out.stderr, "提交失败");
            return Err(AppError::InvalidArgument(format!("git commit 失败：{msg}")));
        }
        Ok(format_command_output(
            &commit_out.stdout,
            &commit_out.stderr,
            "提交成功",
        ))
    } else {
        let commit_out = hidden_command("svn")
            .args(["commit", "--non-interactive", "-m", trimmed])
            .current_dir(&abs_path)
            .output()
            .map_err(|_| {
                AppError::InvalidArgument(
                    "未检测到 svn.exe 命令行工具（TortoiseSVN 安装时需勾选 command line client tools）"
                        .into(),
                )
            })?;
        if !commit_out.status.success() {
            let msg = format_command_output(&commit_out.stdout, &commit_out.stderr, "提交失败");
            return Err(AppError::InvalidArgument(format!("svn commit 失败：{msg}")));
        }
        Ok(format_command_output(
            &commit_out.stdout,
            &commit_out.stderr,
            "SVN 提交成功",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_git_porcelain() {
        let sample = "## main...origin/main\n M src/main.rs\n?? new file.txt\n";
        let st = parse_git_status(sample);
        assert_eq!(st.branch_or_url, "main");
        assert_eq!(st.changes.len(), 2);
        assert_eq!(st.changes[0].status, "M");
        assert_eq!(st.changes[1].status, "?");
    }

    #[test]
    fn parses_svn_xml() {
        let status_xml = r#"<status><target path="."><entry path="src/a.txt"><wc-status item="modified"/></entry></target></status>"#;
        let changes = parse_svn_status_xml(status_xml).unwrap();
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].status, "M");
        assert_eq!(changes[0].path, "src/a.txt");

        let log_xml = r#"<log><logentry revision="42"><author>alice</author><date>2026-12-31T01:00:00Z</date><msg>init</msg></logentry></log>"#;
        let logs = parse_svn_log_xml(log_xml).unwrap();
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].short_hash, "r42");
        assert_eq!(logs[0].author, "alice");
    }

    #[test]
    fn discovers_plain_dirs_without_nested_repos() {
        let tmp = std::env::temp_dir().join(format!("ph_vcs_scan_{}", uuid::Uuid::new_v4()));
        let code_dir = tmp.join("01_code");
        std::fs::create_dir_all(code_dir.join("front").join("src")).unwrap();
        std::fs::create_dir_all(code_dir.join("backend").join("node_modules")).unwrap();
        std::fs::create_dir_all(code_dir.join("apps").join("web").join(".git")).unwrap();

        let mut out = Vec::new();
        discover_repos(&tmp, &code_dir, 0, &mut out);
        out.sort();

        assert_eq!(
            out,
            vec![
                ("backend".into(), "01_code/backend".into(), false, false),
                ("front".into(), "01_code/front".into(), false, false),
                ("web".into(), "01_code/apps/web".into(), true, false),
            ]
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn detects_dual_git_and_svn_and_preserves_choice() {
        let tmp = std::env::temp_dir().join(format!("ph_dual_vcs_{}", uuid::Uuid::new_v4()));
        let code_dir = tmp.join("01_code");
        let dual = code_dir.join("hybrid-app");
        std::fs::create_dir_all(dual.join(".git")).unwrap();
        std::fs::create_dir_all(dual.join(".svn")).unwrap();

        let mut out = Vec::new();
        discover_repos(&tmp, &code_dir, 0, &mut out);
        assert_eq!(
            out,
            vec![("hybrid-app".into(), "01_code/hybrid-app".into(), true, true)]
        );
        assert_eq!(choose_active_vcs(true, true, None), "git");
        assert_eq!(choose_active_vcs(true, true, Some("svn")), "svn");
        assert_eq!(choose_active_vcs(true, true, Some("git")), "git");
        assert_eq!(choose_active_vcs(false, true, Some("git")), "svn");
        assert_eq!(choose_active_vcs(true, false, Some("svn")), "git");
        assert_eq!(choose_active_vcs(false, false, Some("svn")), "none");

        // Root mode also exposes both flags
        let root_found = scan_code_dir(&tmp, &dual, "hybrid-app", "root");
        assert_eq!(
            root_found,
            vec![("hybrid-app".into(), "01_code/hybrid-app".into(), true, true)]
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn validates_svn_url_and_ignores() {
        assert!(validate_svn_url("https://svn.example.com/repo/trunk/").is_ok());
        assert!(validate_svn_url("svn://192.168.1.10/asset_manage").is_ok());
        assert!(validate_svn_url("not-a-url").is_err());
        assert_eq!(
            normalize_svn_ignores("node_modules, dist\n target; .idea"),
            "node_modules dist target .idea"
        );
    }

    #[test]
    fn parses_simple_gitignore_entries() {
        let tmp = std::env::temp_dir().join(format!("ph_gi_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(
            tmp.join(".gitignore"),
            "# comment\n\nnode_modules/\ndist/\n*.log\n!keep.log\nsub/dir/\n.idea\n",
        )
        .unwrap();

        assert_eq!(
            parse_gitignore_entries(&tmp),
            vec!["node_modules", "dist", "*.log", ".idea"]
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn auto_detects_single_repo_root_and_honors_override() {
        let mk_tmp = || {
            let tmp = std::env::temp_dir().join(format!("ph_single_repo_{}", uuid::Uuid::new_v4()));
            let code = tmp.join("01_code");
            std::fs::create_dir_all(&code).unwrap();
            (tmp, code)
        };

        // 1. Empty 01_code -> auto treats 01_code as root
        let (tmp, code) = mk_tmp();
        assert_eq!(
            scan_code_dir(&tmp, &code, "01_code", "auto"),
            vec![("01_code".into(), "01_code".into(), false, false)]
        );
        assert!(scan_code_dir(&tmp, &code, "01_code", "multi").is_empty());
        let _ = std::fs::remove_dir_all(&tmp);

        // 2. Flat files only -> auto treats 01_code as root
        let (tmp, code) = mk_tmp();
        std::fs::write(code.join("main.py"), "print(1)\n").unwrap();
        assert_eq!(
            scan_code_dir(&tmp, &code, "01_code", "auto"),
            vec![("01_code".into(), "01_code".into(), false, false)]
        );
        let _ = std::fs::remove_dir_all(&tmp);

        // 3. Project marker + subdirs -> auto treats 01_code as root; multi lists subdirs
        let (tmp, code) = mk_tmp();
        std::fs::write(code.join("package.json"), "{}").unwrap();
        std::fs::create_dir_all(code.join("src")).unwrap();
        assert_eq!(
            scan_code_dir(&tmp, &code, "01_code", "auto"),
            vec![("01_code".into(), "01_code".into(), false, false)]
        );
        assert_eq!(
            scan_code_dir(&tmp, &code, "01_code", "multi"),
            vec![("src".into(), "01_code/src".into(), false, false)]
        );
        let _ = std::fs::remove_dir_all(&tmp);

        // 4. Plain subdirs without markers -> auto lists subdirs; root forces 01_code
        let (tmp, code) = mk_tmp();
        std::fs::create_dir_all(code.join("backend")).unwrap();
        std::fs::create_dir_all(code.join("frontend")).unwrap();
        assert_eq!(
            scan_code_dir(&tmp, &code, "01_code", "auto"),
            vec![
                ("backend".into(), "01_code/backend".into(), false, false),
                ("frontend".into(), "01_code/frontend".into(), false, false),
            ]
        );
        assert_eq!(
            scan_code_dir(&tmp, &code, "01_code", "root"),
            vec![("01_code".into(), "01_code".into(), false, false)]
        );
        let _ = std::fs::remove_dir_all(&tmp);

        // 5. Nested git repo + marker file -> auto prefers nested multi-repo; root forces 01_code
        let (tmp, code) = mk_tmp();
        std::fs::write(code.join("package.json"), "{}").unwrap();
        std::fs::create_dir_all(code.join("apps").join("web").join(".git")).unwrap();
        assert_eq!(
            scan_code_dir(&tmp, &code, "01_code", "auto"),
            vec![("web".into(), "01_code/apps/web".into(), true, false)]
        );
        assert_eq!(
            scan_code_dir(&tmp, &code, "01_code", "root"),
            vec![("01_code".into(), "01_code".into(), false, false)]
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
