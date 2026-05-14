use crate::error::{JvmzError, Result};
use crate::store::InstallStore;
use std::path::{Path, PathBuf};

pub fn execute(path: &str, name: Option<&str>) -> Result<()> {
    let src = PathBuf::from(path);

    if !src.exists() {
        return Err(JvmzError::Message(format!("路径不存在: {}", src.display())));
    }

    let jdk_root = find_java_home(&src)?;

    let version = if let Some(custom_name) = name {
        custom_name.to_string()
    } else {
        detect_version(&jdk_root)?
    };

    let version_id = format!("local-{}", version);
    let store = InstallStore::new()?;
    let target = store.version_dir(&version_id);

    if store.is_installed(&version_id) {
        return Err(JvmzError::Message(format!(
            "版本 {} 已存在 ({}), 如需覆盖请先删除: jvmz remove {}",
            version,
            target.display(),
            version_id
        )));
    }

    // 创建软链接（绝对路径保证链接不失效）
    let abs_path = std::fs::canonicalize(&jdk_root)
        .unwrap_or(jdk_root);
    eprintln!("创建软链接: {} -> {}", &version, abs_path.display());

    #[cfg(unix)]
    std::os::unix::fs::symlink(&abs_path, &target)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                JvmzError::Message(format!(
                    "权限不足，无法创建软链接。请检查 ~/.jvmz/versions/ 目录权限"
                ))
            } else {
                JvmzError::Io(e)
            }
        })?;

    eprintln!("✓ 添加成功: {} -> {}", version_id, abs_path.display());
    eprintln!("  使用 jvmz use {} 切换到该版本。", &version_id);

    Ok(())
}

fn find_java_home(path: &Path) -> Result<PathBuf> {
    if path.join("bin").join("java").exists() {
        return Ok(path.to_path_buf());
    }

    if path.join("Contents").join("Home").join("bin").join("java").exists() {
        return Ok(path.join("Contents").join("Home"));
    }

    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            let entry_path = entry.path();
            if entry_path.is_dir() || entry_path.is_symlink() {
                if entry_path.join("bin").join("java").exists() {
                    return Ok(entry_path);
                }
                if entry_path.join("Contents").join("Home").join("bin").join("java").exists() {
                    return Ok(entry_path.join("Contents").join("Home"));
                }
            }
        }
    }

    Err(JvmzError::Message(format!(
        "未找到有效的 JDK: {}（目录中需要包含 bin/java）",
        path.display()
    )))
}

fn detect_version(jdk_root: &Path) -> Result<String> {
    let release_file = jdk_root.join("release");
    if release_file.exists() {
        if let Ok(content) = std::fs::read_to_string(&release_file) {
            for line in content.lines() {
                if line.starts_with("JAVA_VERSION=\"") {
                    let version = line
                        .trim_start_matches("JAVA_VERSION=\"")
                        .trim_end_matches('"');
                    let clean = version.split('+').next().unwrap_or(version).to_string();
                    return Ok(clean);
                }
            }
        }
    }

    let java_path = jdk_root.join("bin").join("java");
    if java_path.exists() {
        if let Ok(output) = std::process::Command::new(&java_path).arg("-version").output() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if let Some(line) = stderr.lines().next() {
                if let Some(quote_start) = line.find('"') {
                    if let Some(quote_end) = line[quote_start + 1..].find('"') {
                        let version = &line[quote_start + 1..quote_start + 1 + quote_end];
                        let clean = version.split('+').next().unwrap_or(version).to_string();
                        if !clean.is_empty() {
                            return Ok(clean);
                        }
                    }
                }
            }
        }
    }

    if let Some(dir_name) = jdk_root.parent()
        .and_then(|p| p.file_name())
        .or_else(|| jdk_root.file_name())
    {
        let name = dir_name.to_string_lossy().to_string();
        if name.contains("jdk") || name.contains("java") {
            return Ok(name);
        }
    }

    Err(JvmzError::Message(
        "无法自动检测 JDK 版本，请使用 --name 参数手动指定版本名称".to_string(),
    ))
}
