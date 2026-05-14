use crate::adapter::Distribution;
use crate::error::Result;
use crate::store::InstallStore;
use crate::version::{Arch, Os, VersionResolver, VersionSpec};

pub async fn execute(version: &str) -> Result<()> {
    let spec = VersionSpec::parse(version)?;
    let (distro, raw_version) = spec.resolve()?;
    let resolved_version = VersionResolver::normalize(&raw_version);
    let feature_ver = VersionResolver::feature_version(&resolved_version);

    let store = InstallStore::new()?;
    let distro = Distribution::from_name(distro.as_str())?;

    let arch = Arch::current();
    let os = Os::current();
    let download_info = distro.resolve_download(feature_ver, &arch, &os).await?;
    let version_id = format!("{}-{}", distro.name(), download_info.version);

    if !store.is_installed(&version_id) {
        eprintln!("JDK {} 尚未安装，正在自动安装...", download_info.version);
        crate::cmd::install::execute(version, false).await?;
    }

    store.set_alias("default", &version_id)?;
    store.switch_to(&version_id)?;

    let java_home = store
        .current_java_home()?
        .unwrap_or_else(|| "未知".to_string());

    eprintln!(
        "✓ 已将 JDK {} ({}) 设为默认版本",
        download_info.version, distro.name()
    );
    eprintln!("  JAVA_HOME={}", java_home);

    Ok(())
}
