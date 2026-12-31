use std::path::Path;

use rusqlite::params;
use tauri::State;
use uuid::Uuid;

use crate::db::{with_conn, DbState};
use crate::error::{AppError, AppResult};
use crate::models::ExternalTool;
use crate::utils::hidden_command;

#[tauri::command]
pub fn list_tools(db: State<'_, DbState>) -> AppResult<Vec<ExternalTool>> {
    with_conn(&db, |conn| {
        let mut stmt = conn.prepare(
            "SELECT id, name, exe_path, args_template, kind, icon_key,
                    show_in_toolbar, is_default, enabled, run_as_admin, sort_order
             FROM external_tools
             ORDER BY sort_order ASC, name ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(ExternalTool {
                id: row.get(0)?,
                name: row.get(1)?,
                exe_path: row.get(2)?,
                args_template: row.get(3)?,
                kind: row.get(4)?,
                icon_key: row.get(5)?,
                show_in_toolbar: row.get::<_, i32>(6)? != 0,
                is_default: row.get::<_, i32>(7)? != 0,
                enabled: row.get::<_, i32>(8)? != 0,
                run_as_admin: row.get::<_, i32>(9)? != 0,
                sort_order: row.get(10)?,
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
pub fn save_tool(mut tool: ExternalTool, db: State<'_, DbState>) -> AppResult<ExternalTool> {
    if tool.name.trim().is_empty() {
        return Err(AppError::InvalidArgument("工具名称不能为空".into()));
    }
    if tool.exe_path.trim().is_empty() {
        return Err(AppError::InvalidArgument("可执行文件路径不能为空".into()));
    }
    if tool.id.trim().is_empty() {
        tool.id = Uuid::new_v4().to_string();
    }
    if tool.args_template.trim().is_empty() {
        tool.args_template = "\"{path}\"".into();
    }

    with_conn(&db, |conn| {
        // Ensure only one default per kind.
        if tool.is_default {
            conn.execute(
                "UPDATE external_tools SET is_default = 0 WHERE kind = ?1 AND id != ?2",
                params![tool.kind, tool.id],
            )?;
        }
        conn.execute(
            "INSERT INTO external_tools (
                id, name, exe_path, args_template, kind, icon_key,
                show_in_toolbar, is_default, enabled, run_as_admin, sort_order
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                exe_path = excluded.exe_path,
                args_template = excluded.args_template,
                kind = excluded.kind,
                icon_key = excluded.icon_key,
                show_in_toolbar = excluded.show_in_toolbar,
                is_default = excluded.is_default,
                enabled = excluded.enabled,
                run_as_admin = excluded.run_as_admin,
                sort_order = excluded.sort_order",
            params![
                tool.id,
                tool.name.trim(),
                tool.exe_path.trim(),
                tool.args_template,
                tool.kind,
                tool.icon_key,
                if tool.show_in_toolbar { 1 } else { 0 },
                if tool.is_default { 1 } else { 0 },
                if tool.enabled { 1 } else { 0 },
                if tool.run_as_admin { 1 } else { 0 },
                tool.sort_order,
            ],
        )?;
        Ok(())
    })?;

    Ok(tool)
}

#[tauri::command]
pub fn delete_tool(id: String, db: State<'_, DbState>) -> AppResult<()> {
    with_conn(&db, |conn| {
        conn.execute("DELETE FROM external_tools WHERE id = ?1", params![id])?;
        Ok(())
    })
}

fn find_in_path(exe_name: &str) -> Option<String> {
    let output = hidden_command("where").arg(exe_name).output().ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && Path::new(line).is_file())
        .map(|s| s.to_string())
}

fn find_in_registry(key: &str, value_name: &str) -> Option<String> {
    let output = hidden_command("reg")
        .args(["query", key, "/v", value_name])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.to_lowercase().starts_with(&value_name.to_lowercase()) {
            // Format: `ProcPath    REG_SZ    D:\TortoiseSVN\bin\TortoiseProc.exe`
            if let Some(pos) = trimmed.find("REG_SZ") {
                let val = trimmed[pos + "REG_SZ".len()..].trim().trim_matches('"');
                if !val.is_empty() && Path::new(val).is_file() {
                    return Some(val.to_string());
                }
            } else if let Some(pos) = trimmed.find("REG_EXPAND_SZ") {
                let val = trimmed[pos + "REG_EXPAND_SZ".len()..]
                    .trim()
                    .trim_matches('"');
                if !val.is_empty() && Path::new(val).is_file() {
                    return Some(val.to_string());
                }
            }
        }
    }
    None
}

fn find_first_existing(candidates: &[String]) -> Option<String> {
    candidates
        .iter()
        .find(|p| Path::new(p.as_str()).is_file())
        .cloned()
}

fn find_jetbrains_exe(product_prefix: &str, exe_name: &str) -> Option<String> {
    let bases = [
        r"C:\Program Files\JetBrains",
        r"D:\Program Files\JetBrains",
        r"D:\JetBrains",
    ];
    for base in bases {
        let dir = Path::new(base);
        if !dir.is_dir() {
            continue;
        }
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.to_lowercase().contains(&product_prefix.to_lowercase()) {
                    let exe = entry.path().join("bin").join(exe_name);
                    if exe.is_file() {
                        return Some(exe.to_string_lossy().to_string());
                    }
                }
            }
        }
    }
    None
}

#[tauri::command]
pub fn detect_local_tools() -> AppResult<Vec<ExternalTool>> {
    let mut found = Vec::new();
    let local_app = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let prog_files = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());

    let mut push_tool = |name: &str,
                         exe_path: Option<String>,
                         kind: &str,
                         icon_key: &str,
                         args_template: &str,
                         show_in_toolbar: bool| {
        if let Some(path) = exe_path {
            found.push(ExternalTool {
                id: Uuid::new_v4().to_string(),
                name: name.to_string(),
                exe_path: path,
                args_template: args_template.to_string(),
                kind: kind.to_string(),
                icon_key: Some(icon_key.to_string()),
                show_in_toolbar,
                is_default: false,
                enabled: true,
                run_as_admin: false,
                sort_order: (found.len() as i32) * 10,
            });
        }
    };

    // VS Code
    let vscode = find_first_existing(&[
        format!(r"{local_app}\Programs\Microsoft VS Code\Code.exe"),
        format!(r"{prog_files}\Microsoft VS Code\Code.exe"),
        r"D:\Microsoft VS Code\Code.exe".into(),
    ])
    .or_else(|| find_in_path("Code.exe"));
    push_tool("VS Code", vscode, "editor", "vscode", "\"{path}\"", true);

    // Cursor
    let cursor = find_first_existing(&[
        format!(r"{local_app}\Programs\cursor\Cursor.exe"),
        format!(r"{prog_files}\cursor\Cursor.exe"),
    ]);
    push_tool("Cursor", cursor, "editor", "vscode", "\"{path}\"", true);

    // JetBrains IDEs
    push_tool(
        "IntelliJ IDEA",
        find_jetbrains_exe("IntelliJ IDEA", "idea64.exe"),
        "editor",
        "idea",
        "\"{path}\"",
        true,
    );
    push_tool(
        "PyCharm",
        find_jetbrains_exe("PyCharm", "pycharm64.exe"),
        "editor",
        "idea",
        "\"{path}\"",
        false,
    );
    push_tool(
        "WebStorm",
        find_jetbrains_exe("WebStorm", "webstorm64.exe"),
        "editor",
        "idea",
        "\"{path}\"",
        false,
    );

    // TortoiseGit / TortoiseSVN (registry -> PATH -> common folders)
    let tgit = find_in_registry(r"HKLM\SOFTWARE\TortoiseGit", "ProcPath")
        .or_else(|| find_in_registry(r"HKLM\SOFTWARE\WOW6432Node\TortoiseGit", "ProcPath"))
        .or_else(|| find_in_path("TortoiseGitProc.exe"))
        .or_else(|| {
            find_first_existing(&[
                format!(r"{prog_files}\TortoiseGit\bin\TortoiseGitProc.exe"),
                r"D:\Program Files\TortoiseGit\bin\TortoiseGitProc.exe".into(),
                r"D:\TortoiseGit\bin\TortoiseGitProc.exe".into(),
            ])
        });
    push_tool(
        "TortoiseGit 日志",
        tgit,
        "vcs_gui",
        "git",
        "/command:log /path:\"{path}\"",
        false,
    );

    let tsvn = find_in_registry(r"HKLM\SOFTWARE\TortoiseSVN", "ProcPath")
        .or_else(|| find_in_registry(r"HKLM\SOFTWARE\WOW6432Node\TortoiseSVN", "ProcPath"))
        .or_else(|| find_in_path("TortoiseProc.exe"))
        .or_else(|| {
            find_first_existing(&[
                format!(r"{prog_files}\TortoiseSVN\bin\TortoiseProc.exe"),
                r"D:\Program Files\TortoiseSVN\bin\TortoiseProc.exe".into(),
                r"D:\TortoiseSVN\bin\TortoiseProc.exe".into(),
            ])
        });
    push_tool(
        "TortoiseSVN 日志",
        tsvn,
        "vcs_gui",
        "svn",
        "/command:log /path:\"{path}\"",
        false,
    );

    // Windows Terminal
    let wt = find_in_path("wt.exe");
    push_tool("Windows Terminal", wt, "general", "terminal", "-d \"{path}\"", false);

    // Git / SVN CLIs (informational check / optional tool)
    drop(push_tool);
    if let Some(p) = find_in_path("git.exe") {
        if !found.iter().any(|t| t.exe_path.eq_ignore_ascii_case(&p)) {
            found.push(ExternalTool {
                id: Uuid::new_v4().to_string(),
                name: "Git Bash/CLI".to_string(),
                exe_path: p,
                args_template: "status".to_string(),
                kind: "vcs_gui".to_string(),
                icon_key: Some("git".to_string()),
                show_in_toolbar: false,
                is_default: false,
                enabled: true,
                run_as_admin: false,
                sort_order: (found.len() as i32) * 10,
            });
        }
    }

    Ok(found)
}

#[tauri::command]
pub fn validate_tool_path(exe_path: String) -> AppResult<bool> {
    Ok(Path::new(&exe_path).is_file())
}

fn split_args(rendered: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in rendered.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

#[tauri::command]
pub fn launch_tool(
    tool_id: String,
    target_path: String,
    db: State<'_, DbState>,
) -> AppResult<()> {
    let (exe_path, args_template, run_as_admin): (String, String, bool) = with_conn(&db, |conn| {
        conn.query_row(
            "SELECT exe_path, args_template, run_as_admin FROM external_tools WHERE id = ?1",
            params![tool_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get::<_, i32>(2)? != 0)),
        )
        .map_err(|_| AppError::InvalidArgument("未找到指定的外部工具".into()))
    })?;

    if !Path::new(&exe_path).is_file() {
        return Err(AppError::InvalidArgument(format!(
            "工具路径不存在或无效: {exe_path}"
        )));
    }

    let target = Path::new(&target_path);
    let parent = target
        .parent()
        .unwrap_or(target)
        .to_string_lossy()
        .to_string();

    let rendered = args_template
        .replace("{path}", &target_path)
        .replace("{parent}", &parent);

    #[cfg(target_os = "windows")]
    if run_as_admin {
        let script = "if ($env:PH_ARGS) { Start-Process -FilePath $env:PH_EXE -ArgumentList $env:PH_ARGS -Verb RunAs } else { Start-Process -FilePath $env:PH_EXE -Verb RunAs }";
        let output = hidden_command("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", script])
            .env("PH_EXE", &exe_path)
            .env("PH_ARGS", rendered.trim())
            .output()?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(AppError::InvalidArgument(if err.is_empty() {
                "已取消管理员授权或启动失败".into()
            } else {
                format!("以管理员身份启动失败：{err}")
            }));
        }
        return Ok(());
    }

    let _ = run_as_admin;
    let args = split_args(&rendered);
    let mut cmd = std::process::Command::new(&exe_path);
    cmd.args(args);
    // Avoid spawning stray console windows for CLI helpers, while GUI apps open normally.
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(crate::utils::CREATE_NO_WINDOW);
    }
    cmd.spawn()?;
    Ok(())
}
