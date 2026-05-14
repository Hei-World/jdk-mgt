use crate::error::Result;
use crate::store::InstallStore;

pub fn execute(short: bool) -> Result<()> {
    let store = InstallStore::new()?;
    let versions = store.list_installed()?;
    let current = store.current_version()?;
    let aliases = store.list_aliases()?;

    if versions.is_empty() {
        eprintln!("未安装任何 JDK 版本。");
        eprintln!("使用 jvmz ls-remote 查看可安装的版本。");
        eprintln!("使用 jvmz install <版本> 安装。");
        return Ok(());
    }

    println!("已安装的 JDK:");
    println!();

    for v in &versions {
        let is_current = current.as_deref() == Some(v.as_str());

        if is_current {
            print!("  * ");
        } else {
            print!("    ");
        }

        // 解析版本显示名
        let display = if let Some((alias_name, _)) =
            aliases.iter().find(|(_, target)| target == v)
        {
            format!("{} → {}", v, alias_name)
        } else {
            v.clone()
        };

        if short {
            print!("{}", v);
        } else {
            let path = store.version_dir(v);
            print!("{:<30} {}", display, path.display());
        }

        println!();
    }

    // 别名列表
    let pure_aliases: Vec<_> = aliases
        .iter()
        .filter(|(name, _)| !versions.contains(name))
        .collect();
    if !pure_aliases.is_empty() {
        println!();
        println!("别名:");
        for (name, target) in &pure_aliases {
            println!("  {} → {}", name, target);
        }
    }

    Ok(())
}
