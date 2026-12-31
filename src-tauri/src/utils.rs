use std::path::{Component, Path, PathBuf};
use std::process::Command;

use crate::error::{AppError, AppResult};

#[cfg(target_os = "windows")]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Create a Command configured to hide console windows on Windows.
pub fn hidden_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Sanitize a display name into a valid Windows folder/file name.
pub fn sanitize_windows_name(name: &str) -> AppResult<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(AppError::InvalidArgument("名称不能为空".into()));
    }
    let cleaned: String = trimmed
        .chars()
        .map(|c| match c {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            other => other,
        })
        .collect();
    let cleaned = cleaned.trim_end_matches(['.', ' ']).to_string();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        return Err(AppError::InvalidArgument("名称包含非法字符或无效".into()));
    }
    // Guard Windows reserved device names
    let upper = cleaned.to_ascii_uppercase();
    let stem = upper.split('.').next().unwrap_or(&upper);
    let reserved = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7",
        "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    if reserved.contains(&stem) {
        return Err(AppError::InvalidArgument(format!(
            "名称 \"{cleaned}\" 是 Windows 系统保留名"
        )));
    }
    Ok(cleaned)
}

/// Validate a single file or folder name (must not contain path separators or traversal).
pub fn validate_entry_name(name: &str) -> AppResult<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(AppError::InvalidArgument("名称不能为空".into()));
    }
    if trimmed.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) {
        return Err(AppError::InvalidArgument(
            "名称不能包含 \\ / : * ? \" < > | 等字符".into(),
        ));
    }
    if trimmed == "." || trimmed == ".." || trimmed.ends_with(['.', ' ']) {
        return Err(AppError::InvalidArgument("无效的文件或文件夹名称".into()));
    }
    Ok(trimmed.to_string())
}

/// Normalize a path lexically (resolving `.` and `..`) without requiring it to exist on disk.
pub fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Check whether `target` stays strictly inside (or equal to) `base`.
/// Case-insensitive on Windows to match NTFS semantics.
pub fn is_within_dir(base: &Path, target: &Path) -> bool {
    let norm_base = normalize_path(base);
    let norm_target = normalize_path(target);

    #[cfg(target_os = "windows")]
    {
        let b = norm_base
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_lowercase();
        let t = norm_target
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_lowercase();
        if t == b {
            return true;
        }
        let b_prefix = if b.ends_with('\\') {
            b
        } else {
            format!("{b}\\")
        };
        t.starts_with(&b_prefix)
    }

    #[cfg(not(target_os = "windows"))]
    {
        norm_target.starts_with(&norm_base)
    }
}

/// Safely join a relative sub-path onto `base`, preventing directory traversal.
pub fn safe_join(base: &Path, rel_path: &str) -> AppResult<PathBuf> {
    let cleaned = rel_path.trim().replace('/', "\\");
    let rel = Path::new(&cleaned);
    for comp in rel.components() {
        match comp {
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(AppError::InvalidArgument("路径越界，已拒绝操作".into()));
            }
            _ => {}
        }
    }
    let joined = if cleaned.is_empty() {
        base.to_path_buf()
    } else {
        base.join(rel)
    };
    if !is_within_dir(base, &joined) {
        return Err(AppError::InvalidArgument("路径越界，已拒绝操作".into()));
    }
    Ok(joined)
}

/// Detect whether a filename is an Office lock or Windows system temp file.
pub fn is_temp_or_system_file(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.starts_with("~$")
        || lower == "thumbs.db"
        || lower == "desktop.ini"
        || lower == ".ds_store"
}

/// Map common Windows sharing violation errors to friendly Chinese messages.
pub fn friendly_io_error(err: std::io::Error) -> AppError {
    if let Some(code) = err.raw_os_error() {
        // ERROR_SHARING_VIOLATION (32) / ERROR_LOCK_VIOLATION (33)
        if code == 32 || code == 33 {
            return AppError::InvalidArgument(
                "文件正被其他程序占用，请关闭后重试".into(),
            );
        }
    }
    AppError::Io(err)
}

/// Generate a unique path in `dir` by appending ` (1)`, ` (2)`, etc.
pub fn unique_dest_path(dir: &Path, file_name: &str) -> PathBuf {
    let candidate = dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(file_name);
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| file_name.to_string());
    let ext = path.extension().map(|e| e.to_string_lossy().to_string());

    for i in 1..10_000 {
        let new_name = match &ext {
            Some(e) if !e.is_empty() => format!("{stem} ({i}).{e}"),
            _ => format!("{stem} ({i})"),
        };
        let next = dir.join(new_name);
        if !next.exists() {
            return next;
        }
    }
    dir.join(format!("{file_name}.copy"))
}

/// Generate duplicate name in the same directory: `名称 - 副本.ext`.
pub fn duplicate_dest_path(source: &Path) -> PathBuf {
    let parent = source.parent().unwrap_or_else(|| Path::new("."));
    let file_name = source
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "item".into());

    let (stem, ext) = if source.is_dir() {
        (file_name, None)
    } else {
        let p = Path::new(&file_name);
        let stem = p
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| file_name.clone());
        let ext = p.extension().map(|e| e.to_string_lossy().to_string());
        (stem, ext)
    };

    let first = match &ext {
        Some(e) if !e.is_empty() => format!("{stem} - 副本.{e}"),
        _ => format!("{stem} - 副本"),
    };
    let candidate = parent.join(&first);
    if !candidate.exists() {
        return candidate;
    }
    for i in 2..10_000 {
        let name = match &ext {
            Some(e) if !e.is_empty() => format!("{stem} - 副本 ({i}).{e}"),
            _ => format!("{stem} - 副本 ({i})"),
        };
        let next = parent.join(name);
        if !next.exists() {
            return next;
        }
    }
    candidate
}

/// Validate an English-only disk directory name (ASCII letters, digits, `_`, `-`, `.`).
pub fn validate_english_dir_name(name: &str) -> AppResult<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(AppError::InvalidArgument("目录名不能为空".into()));
    }
    if trimmed == "." || trimmed == ".." || trimmed.starts_with('.') || trimmed.ends_with('.') {
        return Err(AppError::InvalidArgument("目录名不能以点开头或结尾".into()));
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return Err(AppError::InvalidArgument(
            "目录名仅支持纯英文、数字、下划线(_)、连字符(-)和点(.)，不能包含中文或空格".into(),
        ));
    }
    let upper = trimmed.to_ascii_uppercase();
    let stem = upper.split('.').next().unwrap_or(&upper);
    let reserved = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7",
        "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    if reserved.contains(&stem) {
        return Err(AppError::InvalidArgument(format!(
            "目录名 \"{trimmed}\" 是 Windows 系统保留名"
        )));
    }
    Ok(trimmed.to_string())
}

/// Parse default folder template JSON from `settings` table.
pub fn default_folder_templates() -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    map.insert("code".into(), "01_code".into());
    map.insert("reference".into(), "02_reference".into());
    map.insert("ui_design".into(), "03_ui_design".into());
    map.insert("feedback".into(), "04_feedback".into());
    map.insert("delivery".into(), "05_delivery".into());
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_replaces_illegal_chars() {
        assert_eq!(sanitize_windows_name("GIS:平台/v1*").unwrap(), "GIS_平台_v1_");
        assert!(sanitize_windows_name("   ").is_err());
        assert!(sanitize_windows_name("CON").is_err());
        assert!(sanitize_windows_name("..").is_err());
    }

    #[test]
    fn validates_english_dir_name() {
        assert_eq!(validate_english_dir_name("gis_platform-v2").unwrap(), "gis_platform-v2");
        assert!(validate_english_dir_name("测试项目").is_err());
        assert!(validate_english_dir_name("my app").is_err());
        assert!(validate_english_dir_name(".hidden").is_err());
        assert!(validate_english_dir_name("CON").is_err());
    }

    #[test]
    fn safe_join_blocks_traversal() {
        let base = Path::new(r"D:\Projects\Demo\02_参考文件");
        assert!(safe_join(base, r"sub\file.txt").is_ok());
        assert!(safe_join(base, r"..\secret.txt").is_err());
        assert!(safe_join(base, r"C:\Windows\System32").is_err());
    }

    #[test]
    fn temp_files_detected() {
        assert!(is_temp_or_system_file("~$报告.docx"));
        assert!(is_temp_or_system_file("Thumbs.db"));
        assert!(is_temp_or_system_file("desktop.ini"));
        assert!(!is_temp_or_system_file("报告.docx"));
    }
}
