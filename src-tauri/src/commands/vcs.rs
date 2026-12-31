use std::path::{Path, PathBuf};

use rusqlite::params;
use serde::Serialize;
use tauri::State;
use uuid::Uuid;

use crate::db::{with_conn, DbState};
use crate::error::{AppError, AppResult};
use crate::models::CodeRepo;
use crate::utils::hidden_command;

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
}

#[derive(Debug, Clone, Serialize)]
pub struct VcsCommit {
    pub hash: String,
    pub short_hash: String,
    pub author: String,
    pub date: String,
    pub message: String,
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
            "SELECT r.id, r.project_id, r.name, r.rel_path, r.vcs_type, r.preferred_tool_id, p.dir_name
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
                        preferred_tool_id: row.get(5)?,
                    },
                    row.get(6)?,
                ))
            },
        )
        .map_err(|_| AppError::InvalidArgument("未找到指定的代码仓库".into()))
    })?;

    let abs = get_workspace_root(db)?.join(dir_name).join(&repo.rel_path);
    Ok((repo, abs))
}

fn discover_repos(base: &Path, current: &Path, depth: usize, out: &mut Vec<(String, String, String)>) {
    if depth > 2 || !current.is_dir() {
        return;
    }

    let is_git = current.join(".git").exists();
    let is_svn = current.join(".svn").exists();
    if is_git || is_svn {
        let vcs_type = if is_git { "git" } else { "svn" }.to_string();
        let rel = current
            .strip_prefix(base)
            .unwrap_or(current)
            .to_string_lossy()
            .replace('\\', "/");
        let name = current
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "repo".into());
        out.push((name, rel, vcs_type));
        // Don't recurse inside a discovered git/svn repo root
        return;
    }

    if let Ok(entries) = std::fs::read_dir(current) {
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.is_dir() {
                let dname = entry.file_name().to_string_lossy().to_string();
                if dname.starts_with('.') || dname == "node_modules" || dname == "target" {
                    continue;
                }
                discover_repos(base, &path, depth + 1, out);
            }
        }
    }
}

#[tauri::command]
pub fn scan_repos(project_id: String, db: State<'_, DbState>) -> AppResult<Vec<CodeRepo>> {
    let root = get_workspace_root(&db)?;
    let (dir_name, code_folder): (String, String) = with_conn(&db, |conn| {
        conn.query_row(
            "SELECT p.dir_name, COALESCE(m.folder_name, '01_code')
             FROM projects p
             LEFT JOIN project_modules m ON m.project_id = p.id AND m.module_key = 'code'
             WHERE p.id = ?1",
            [&project_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|_| AppError::InvalidArgument("未找到指定项目".into()))
    })?;

    let project_dir = root.join(&dir_name);
    let code_dir = project_dir.join(&code_folder);
    if !code_dir.is_dir() {
        return Ok(Vec::new());
    }

    let mut discovered = Vec::new();
    discover_repos(&project_dir, &code_dir, 0, &mut discovered);

    with_conn(&db, |conn| {
        // Keep existing preferred_tool_id mappings by rel_path
        let mut existing = std::collections::HashMap::<String, (String, Option<String>)>::new();
        let mut stmt = conn.prepare(
            "SELECT id, rel_path, preferred_tool_id FROM code_repos WHERE project_id = ?1",
        )?;
        let rows = stmt.query_map([&project_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?))
        })?;
        for r in rows {
            let (id, rel, pref) = r?;
            existing.insert(rel, (id, pref));
        }

        conn.execute("DELETE FROM code_repos WHERE project_id = ?1", [&project_id])?;

        let mut result = Vec::new();
        for (name, rel_path, vcs_type) in discovered {
            let (id, preferred_tool_id) = existing
                .remove(&rel_path)
                .unwrap_or_else(|| (Uuid::new_v4().to_string(), None));

            conn.execute(
                "INSERT INTO code_repos (id, project_id, name, rel_path, vcs_type, preferred_tool_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id, project_id, name, rel_path, vcs_type, preferred_tool_id],
            )?;
            result.push(CodeRepo {
                id,
                project_id: project_id.clone(),
                name,
                rel_path,
                vcs_type,
                preferred_tool_id,
            });
        }
        Ok(result)
    })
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
        Ok(parse_git_status(&String::from_utf8_lossy(&output.stdout)))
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
        Ok(RepoStatus {
            vcs_type: "svn".into(),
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
        let add_out = hidden_command("git")
            .env("GIT_TERMINAL_PROMPT", "0")
            .args(["add", "-A"])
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
}
