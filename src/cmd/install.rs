use crate::adapter::Distribution;
use crate::download::{download_file, extract_tar_gz, sha256_checksum, verify_checksum};
use crate::error::{JvmzError, Result};
use crate::store::InstallStore;
use crate::version::{Arch, Os, VersionResolver, VersionSpec};
use std::path::PathBuf;

/// 提示用户确认 yes/no
fn confirm(prompt: &str) -> bool {
    eprint!("{} [y/N] ", prompt);
    let mut input = String::new();
    std::io::stdin().read_line(&mut input).ok();
    input.trim().to_lowercase() == "y"
}

/// 检查本地是否已有同主版本的 JDK（包括手动添加的）
fn check_local_conflict(store: &InstallStore, feature_ver: u64) -> Result<Vec<String>> {
    let installed = store.list_installed()?;
    let mut conflicts = Vec::new();
    for id in &installed {
        // 检查版本号是否包含目标主版本号
        let parts: Vec<&str> = id.splitn(2, '-').collect();
        if parts.len() == 2 {
            let ver_part = parts[1];
            let fv = VersionResolver::feature_version(ver_part);
            if fv == feature_ver {
                conflicts.push(id.clone());
            }
        }
    }
    Ok(conflicts)
}

pub async fn execute(version: &str, force: bool) -> Result<()> {
    let spec = VersionSpec::parse(version)?;
    let (distro, raw_version) = spec.resolve()?;
    let resolved_version = VersionResolver::normalize(&raw_version);
    let feature_ver = VersionResolver::feature_version(&resolved_version);

    let store = InstallStore::new()?;
    let distro = Distribution::from_name(distro.as_str())?;

    let arch = Arch::current();
    let os = Os::current();

    // 检查本地是否有同版本的 JDK（手动添加的）
    if !force {
        let conflicts = check_local_conflict(&store, feature_ver)?;
        for conflict in &conflicts {
            eprintln!(
                "⚠ 本地已有 JDK {} 版本: {}",
                feature_ver, conflict
            );
        }
        if !conflicts.is_empty() {
            if !confirm("本地已存在相同版本，是否继续下载并安装？") {
                eprintln!("已取消安装。");
                return Ok(());
            }
        }
    }

    eprintln!(
        "正在获取 JDK {} ({} / {}-{}) 的下载信息...",
        feature_ver, distro.name(), os.as_adoptium_str(), arch.as_adoptium_str()
    );

    let download_info = distro.resolve_download(feature_ver, &arch, &os).await?;
    let version_id = format!("{}-{}", distro.name(), download_info.version);

    if store.is_installed(&version_id) && !force {
        eprintln!(
            "JDK {} ({}) 已安装。使用 jvmz use {} 切换。",
            download_info.version, distro.name(), &raw_version
        );
        return Ok(());
    }

    let download_path = store.download_path(&version_id);
    if !download_path.exists() || force {
        eprintln!("正在下载 JDK {}...", download_info.version);
        download_file(&download_info.url, &download_path).await?;
    } else {
        eprintln!("使用缓存: {}", download_path.display());
    }

    eprintln!("正在校验文件完整性...");
    let actual_checksum = sha256_checksum(&download_path).await?;
    verify_checksum(&actual_checksum, &download_info.checksum)?;
    eprintln!("校验通过 ✓");

    let temp_dir = std::env::temp_dir().join(format!("jvmz-{}", &version_id));
    if temp_dir.exists() {
        std::fs::remove_dir_all(&temp_dir).map_err(JvmzError::Io)?;
    }

    eprintln!("正在解压...");
    extract_tar_gz(&download_path, &temp_dir).await?;

    let jdk_root = find_jdk_root(&temp_dir)?;

    eprintln!("正在安装...");
    store.install_version(&version_id, &jdk_root)?;

    if temp_dir.exists() {
        std::fs::remove_dir_all(&temp_dir).ok();
    }

    eprintln!(
        "✓ 安装成功: JDK {} ({})",
        download_info.version, distro.name()
    );
    eprintln!("  路径: {}", store.version_dir(&version_id).display());
    eprintln!("  使用 jvmz use {} 切换到该版本。", &raw_version);

    Ok(())
}

fn find_jdk_root(extracted: &PathBuf) -> Result<PathBuf> {
    // 标准结构: bin/java
    if extracted.join("bin").join("java").exists() {
        return Ok(extracted.clone());
    }

    // macOS .jdk 包: Contents/Home/bin/java
    if extracted.join("Contents").join("Home").join("bin").join("java").exists() {
        return Ok(extracted.join("Contents").join("Home"));
    }

    let entries = std::fs::read_dir(extracted).map_err(JvmzError::Io)?;
    for entry in entries {
        let entry = entry.map_err(JvmzError::Io)?;
        let path = entry.path();
        if !entry.file_type().map(|t| t.is_dir() || t.is_symlink()).unwrap_or(false) {
            continue;
        }

        // 子目录中有 bin/java
        if path.join("bin").join("java").exists() {
            return Ok(path);
        }

        // 子目录中有 Contents/Home/bin/java (macOS .jdk)
        if path.join("Contents").join("Home").join("bin").join("java").exists() {
            return Ok(path.join("Contents").join("Home"));
        }
    }

    Err(JvmzError::Extraction("解压后未找到 JDK 根目录 (bin/java)".to_string()))
}
