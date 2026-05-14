use crate::adapter::Distribution;
use crate::error::Result;

pub async fn execute(distro: Option<String>, lts_only: bool) -> Result<()> {
    let distro_name = distro.unwrap_or_else(|| "temurin".to_string());
    let distro = Distribution::from_name(&distro_name)?;

    eprintln!("正在获取可安装的 JDK 版本...");
    let releases = distro.available_releases().await?;

    let filtered: Vec<_> = if lts_only {
        releases.into_iter().filter(|r| r.is_lts).collect()
    } else {
        releases
    };

    if filtered.is_empty() {
        eprintln!("没有可安装的版本。");
        return Ok(());
    }

    println!("{} 可安装的 JDK 版本:", distro.name());
    println!();

    for release in &filtered {
        let lts_tag = if release.is_lts { " [LTS]" } else { "" };
        println!("  JDK {}{}", release.feature_version, lts_tag);
    }

    println!();
    println!("使用 jvmz install <版本号> 安装。");
    if let Some(first) = filtered.first() {
        println!("示例: jvmz install {}", first.feature_version);
    }

    Ok(())
}
