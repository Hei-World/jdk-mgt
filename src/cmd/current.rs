use crate::error::{JvmzError, Result};
use crate::store::InstallStore;

pub fn execute() -> Result<()> {
    let store = InstallStore::new()?;

    let version_id = store.current_version()?.ok_or(JvmzError::NoCurrentVersion)?;
    let java_home = store
        .current_java_home()?
        .ok_or(JvmzError::NoCurrentVersion)?;

    // 尝试解析版本信息
    let parts: Vec<&str> = version_id.splitn(2, '-').collect();
    let distro = parts.first().unwrap_or(&"unknown");
    let version = parts.get(1).copied().unwrap_or(&version_id);

    println!("当前 JDK 版本");
    println!("  发行版:     {}", distro);
    println!("  版本:       {}", version);
    println!("  JAVA_HOME: {}", java_home);

    // 尝试执行 java -version
    let java_path = format!("{}/bin/java", java_home);
    if std::path::Path::new(&java_path).exists() {
        println!("  Java 二进制: {}", java_path);
    }

    Ok(())
}
