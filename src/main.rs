mod adapter;
mod cli;
mod cmd;
mod download;
mod error;
mod store;
mod version;

use clap::{CommandFactory, Parser};
use clap_complete::{generate, Shell as CompletionShell};
use cli::{Cli, Commands, Shell};
use error::Result;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "jvmz=warn".into()),
        )
        .with_target(false)
        .init();

    let cli = Cli::parse();

    let rt = tokio::runtime::Runtime::new().expect("无法创建异步运行时");

    let result = match &cli.command {
        Commands::Install { version, force } => {
            rt.block_on(cmd::install::execute(version, *force))
        }
        Commands::Use { version } => {
            rt.block_on(cmd::use_cmd::execute(version))
        }
        Commands::Current => cmd::current::execute(),
        Commands::List { short } => cmd::list::execute(*short),
        Commands::ListRemote { distro, lts } => {
            rt.block_on(cmd::list_remote::execute(distro.clone(), *lts))
        }
        Commands::Default { version } => {
            rt.block_on(cmd::default_cmd::execute(version))
        }
        Commands::Add { path, name } => {
            cmd::add::execute(path, name.as_deref())
        }
        Commands::Alias { name, version } => {
            set_alias(name, version)
        }
        Commands::Unalias { name } => {
            remove_alias(name)
        }
        Commands::Uninstall { version } => {
            rt.block_on(uninstall(version))
        }
        Commands::Env { shell, use_on_cd } => {
            cmd::env_cmd::execute(shell.clone(), *use_on_cd)
        }
        Commands::Prune => prune(),
        Commands::Completions { shell } => {
            generate_completions(shell.clone());
            Ok(())
        }
        Commands::Exec { version, command } => {
            rt.block_on(exec_with_version(version, command))
        }
    };

    if let Err(e) = result {
        eprintln!("错误: {}", e);
        std::process::exit(1);
    }
}

fn set_alias(name: &str, version: &str) -> Result<()> {
    let store = store::InstallStore::new()?;

    let rt = tokio::runtime::Runtime::new().expect("无法创建异步运行时");
    let version_id = rt.block_on(async {
        let spec = version::VersionSpec::parse(version)?;
        let (distro, raw_version) = spec.resolve()?;
        let resolved = version::VersionResolver::normalize(&raw_version);
        let feature_ver = version::VersionResolver::feature_version(&resolved);

        let distro = adapter::Distribution::from_name(distro.as_str())?;
        let arch = version::Arch::current();
        let os = version::Os::current();
        let info = distro.resolve_download(feature_ver, &arch, &os).await?;

        Ok::<String, error::JvmzError>(format!("{}-{}", distro.name(), info.version))
    })?;

    store.set_alias(name, &version_id)?;
    eprintln!("✓ 已创建别名: {} → {}", name, version_id);
    Ok(())
}

fn remove_alias(name: &str) -> Result<()> {
    let store = store::InstallStore::new()?;
    store.remove_alias(name)?;
    eprintln!("✓ 已删除别名: {}", name);
    Ok(())
}

async fn uninstall(version: &str) -> Result<()> {
    let store = store::InstallStore::new()?;

    // 直接传入 version_id 格式（如 local-17.0.16）
    if version.starts_with("local-")
        || version.starts_with("temurin-")
        || version.starts_with("zulu-")
        || version.starts_with("oracle-")
        || version.starts_with("corretto-")
    {
        let report = store.uninstall(version)?;
        print_uninstall_report(&report);
        return Ok(());
    }

    let spec = version::VersionSpec::parse(version)?;
    let (distro, raw_version) = spec.resolve()?;
    let feature_ver = version::VersionResolver::feature_version(
        &version::VersionResolver::normalize(&raw_version),
    );

    let distro = adapter::Distribution::from_name(distro.as_str())?;
    let arch = version::Arch::current();
    let os = version::Os::current();
    let info = distro.resolve_download(feature_ver, &arch, &os).await?;
    let version_id = format!("{}-{}", distro.name(), info.version);

    let report = store.uninstall(&version_id)?;
    print_uninstall_report(&report);
    Ok(())
}

fn print_uninstall_report(report: &store::UninstallReport) {
    if report.was_symlink {
        eprintln!("✓ 已移除软链接: {}", report.version_id);
        eprintln!("  原始 JDK 文件未被删除，可从原路径继续使用。");
    } else {
        eprintln!("✓ 已卸载: {}", report.version_id);
        eprintln!("  版本目录已彻底删除。");
    }

    if report.cache_cleaned {
        eprintln!("  ✓ 下载缓存已清理。");
    }
    if report.current_cleaned {
        eprintln!("  ✓ 当前版本引用已清理。");
    }
}

fn prune() -> Result<()> {
    let store = store::InstallStore::new()?;
    store.prune_cache()?;
    eprintln!("✓ 下载缓存已清理");
    Ok(())
}

fn generate_completions(shell: Shell) {
    let completion_shell = match shell {
        Shell::Bash => CompletionShell::Bash,
        Shell::Zsh => CompletionShell::Zsh,
        Shell::Fish => CompletionShell::Fish,
    };

    let mut cmd = Cli::command();
    generate(completion_shell, &mut cmd, "jvmz", &mut std::io::stdout());
}

async fn exec_with_version(version: &str, command: &[String]) -> Result<()> {
    use std::process::Stdio;

    cmd::use_cmd::execute(version).await?;

    if command.is_empty() {
        return Err(error::JvmzError::Message(
            "请指定要执行的命令。示例: jvmz exec 21 -- java -version".to_string(),
        ));
    }

    let store = store::InstallStore::new()?;
    let java_home = store
        .current_java_home()?
        .ok_or(error::JvmzError::NoCurrentVersion)?;

    let status = std::process::Command::new(&command[0])
        .args(&command[1..])
        .env("JAVA_HOME", &java_home)
        .env(
            "PATH",
            format!("{}/bin:{}", java_home, std::env::var("PATH").unwrap_or_default()),
        )
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| error::JvmzError::Message(format!("无法执行命令: {}", e)))?
        .wait()
        .map_err(|e| error::JvmzError::Message(format!("命令执行失败: {}", e)))?;

    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }

    Ok(())
}
