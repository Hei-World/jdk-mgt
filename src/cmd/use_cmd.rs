use crate::adapter::Distribution;
use crate::error::{JvmzError, Result};
use crate::store::InstallStore;
use crate::version::{Arch, Os, VersionResolver, VersionSpec};

const KNOWN_PREFIXES: &[&str] = &["temurin-", "local-", "zulu-", "oracle-", "corretto-"];

fn is_version_id(s: &str) -> bool {
    KNOWN_PREFIXES.iter().any(|p| s.starts_with(p))
}

/// 从已安装版本中查找匹配的本地版本
fn match_local_version(store: &InstallStore, version: &str) -> Result<Option<String>> {
    let installed = store.list_installed()?;
    // 先匹配后缀：local-1.8 匹配 local-1.8.0_302
    let v = version.trim().to_lowercase();
    for version_id in &installed {
        if version_id.ends_with(&v) || version_id.contains(&v) {
            return Ok(Some(version_id.clone()));
        }
    }
    Ok(None)
}

pub async fn execute(version: &str) -> Result<()> {
    // 已经是 version_id 格式，直接切换
    if is_version_id(version) {
        let store = InstallStore::new()?;
        if !store.is_installed(version) {
            return Err(JvmzError::VersionNotInstalled(version.to_string()));
        }
        return switch_to_version_id(&store, version);
    }

    let store = InstallStore::new()?;

    // 先尝试匹配本地已安装的版本（离线优先）
    if let Some(matched) = match_local_version(&store, version)? {
        return switch_to_version_id(&store, &matched);
    }

    // 未匹配到本地版本，走 API 查询 + 自动安装
    let spec = VersionSpec::parse(version)?;
    let (distro_name, raw_version) = spec.resolve()?;
    let resolved_version = VersionResolver::normalize(&raw_version);
    let feature_ver = VersionResolver::feature_version(&resolved_version);

    let distro = Distribution::from_name(distro_name.as_str())?;
    let arch = Arch::current();
    let os = Os::current();

    let download_info = distro.resolve_download(feature_ver, &arch, &os).await?;
    let version_id = format!("{}-{}", distro.name(), download_info.version);

    if !store.is_installed(&version_id) {
        eprintln!("JDK {} 尚未安装，正在自动安装...", download_info.version);
        crate::cmd::install::execute(version, false).await?;
    }

    switch_to_version_id(&store, &version_id)
}

fn switch_to_version_id(store: &InstallStore, version_id: &str) -> Result<()> {
    store.switch_to(version_id)?;

    let java_home = store
        .current_java_home()?
        .unwrap_or_else(|| "未知".to_string());

    let mut distro_name = "temurin";
    let mut version_part = version_id;
    for prefix in KNOWN_PREFIXES {
        if version_id.starts_with(prefix) {
            distro_name = prefix.trim_end_matches('-');
            version_part = version_id.strip_prefix(prefix).unwrap_or(version_id);
            break;
        }
    }

    eprintln!("✓ 已切换到 JDK {} ({})", version_part, distro_name);
    eprintln!("  JAVA_HOME={}", java_home);

    let java_path = format!("{}/bin/java", java_home);
    if std::path::Path::new(&java_path).exists() {
        eprintln!("  java: {}", java_path);
    }

    Ok(())
}
