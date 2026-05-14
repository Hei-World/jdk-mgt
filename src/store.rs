use crate::error::{JvmzError, Result};
use std::path::PathBuf;

/// 管理 ~/.jvmz/ 目录的安装存储
pub struct InstallStore {
    root: PathBuf,
}

/// 卸载操作报告
#[derive(Debug)]
pub struct UninstallReport {
    pub version_id: String,
    /// 本地添加的软链接（只删链接，不删原始文件）
    pub was_symlink: bool,
    /// 清理了下载缓存
    pub cache_cleaned: bool,
    /// 当前 current 软链接已清理（避免悬挂）
    pub current_cleaned: bool,
}

impl InstallStore {
    pub fn new() -> Result<Self> {
        let home = dirs::home_dir().ok_or_else(|| {
            JvmzError::Message("无法获取用户主目录".to_string())
        })?;

        let root = home.join(".jvmz");
        let store = InstallStore { root };

        // 确保必要目录存在
        store.ensure_dirs()?;

        Ok(store)
    }

    fn ensure_dirs(&self) -> Result<()> {
        std::fs::create_dir_all(self.versions_dir())
            .map_err(JvmzError::Io)?;
        std::fs::create_dir_all(self.downloads_dir())
            .map_err(JvmzError::Io)?;
        std::fs::create_dir_all(self.aliases_dir())
            .map_err(JvmzError::Io)?;
        Ok(())
    }

    // ========== 目录路径 ==========

    pub fn root(&self) -> &PathBuf {
        &self.root
    }

    pub fn versions_dir(&self) -> PathBuf {
        self.root.join("versions")
    }

    pub fn downloads_dir(&self) -> PathBuf {
        self.root.join("downloads")
    }

    pub fn aliases_dir(&self) -> PathBuf {
        self.root.join("aliases")
    }

    pub fn current_symlink(&self) -> PathBuf {
        self.root.join("current")
    }

    /// JDK 安装目录路径
    pub fn version_dir(&self, version_id: &str) -> PathBuf {
        self.versions_dir().join(version_id)
    }

    /// 下载缓存文件路径
    pub fn download_path(&self, version_id: &str) -> PathBuf {
        self.downloads_dir().join(format!("{}.tar.gz", version_id))
    }

    // ========== 安装 ==========

    /// 版本是否已安装
    pub fn is_installed(&self, version_id: &str) -> bool {
        self.version_dir(version_id).join("bin").join("java").exists()
            || self.version_dir(version_id).join("bin").join("java.exe").exists()
    }

    /// 列出所有已安装版本（目录和软链接都算）
    pub fn list_installed(&self) -> Result<Vec<String>> {
        let mut versions = Vec::new();
        let entries = std::fs::read_dir(self.versions_dir())
            .map_err(JvmzError::Io)?;

        for entry in entries {
            let entry = entry.map_err(JvmzError::Io)?;
            let ft = entry.file_type().map_err(JvmzError::Io)?;
            if ft.is_dir() || ft.is_symlink() {
                if let Ok(name) = entry.file_name().into_string() {
                    versions.push(name);
                }
            }
        }

        versions.sort();
        Ok(versions)
    }

    /// 移动解压后的 JDK 到版本目录
    pub fn install_version(
        &self,
        version_id: &str,
        extracted_path: &PathBuf,
    ) -> Result<()> {
        let target = self.version_dir(version_id);

        if target.exists() {
            std::fs::remove_dir_all(&target).map_err(JvmzError::Io)?;
        }

        // 移动解压后的内容
        std::fs::rename(extracted_path, &target).map_err(JvmzError::Io)?;

        Ok(())
    }

    // ========== 切换版本 ==========

    /// 原子切换当前 JDK 版本
    pub fn switch_to(&self, version_id: &str) -> Result<()> {
        let target = self.version_dir(version_id);
        if !target.exists() {
            return Err(JvmzError::VersionNotInstalled(version_id.to_string()));
        }

        let current = self.current_symlink();
        let tmp_link = self.root.join("current.tmp");

        // 创建临时 symlink
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&target, &tmp_link)
                .map_err(JvmzError::Io)?;
        }

        // 原子替换
        std::fs::rename(&tmp_link, &current).map_err(JvmzError::Io)?;

        Ok(())
    }

    /// 获取当前使用的版本 ID
    pub fn current_version(&self) -> Result<Option<String>> {
        let current = self.current_symlink();
        if !current.exists() {
            return Ok(None);
        }

        let target = std::fs::read_link(&current).map_err(JvmzError::Io)?;
        let version_id = target
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_string());

        Ok(version_id)
    }

    /// 获取当前 JDK 的 JAVA_HOME
    pub fn current_java_home(&self) -> Result<Option<String>> {
        let current = self.current_symlink();
        if !current.exists() {
            return Ok(None);
        }

        // 解析真实路径
        let real_path = std::fs::canonicalize(&current).map_err(JvmzError::Io)?;
        Ok(Some(real_path.to_string_lossy().to_string()))
    }

    // ========== 别名管理 ==========

    pub fn set_alias(&self, name: &str, version_id: &str) -> Result<()> {
        let path = self.aliases_dir().join(name);
        std::fs::write(&path, version_id).map_err(JvmzError::Io)?;
        Ok(())
    }

    #[allow(dead_code)]
    pub fn get_alias(&self, name: &str) -> Result<Option<String>> {
        let path = self.aliases_dir().join(name);
        if !path.exists() {
            return Ok(None);
        }
        let content = std::fs::read_to_string(&path).map_err(JvmzError::Io)?;
        Ok(Some(content.trim().to_string()))
    }

    pub fn remove_alias(&self, name: &str) -> Result<()> {
        let path = self.aliases_dir().join(name);
        if path.exists() {
            std::fs::remove_file(&path).map_err(JvmzError::Io)?;
        }
        Ok(())
    }

    pub fn list_aliases(&self) -> Result<Vec<(String, String)>> {
        let mut aliases = Vec::new();
        let entries = std::fs::read_dir(self.aliases_dir())
            .map_err(JvmzError::Io)?;

        for entry in entries {
            let entry = entry.map_err(JvmzError::Io)?;
            if entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
                if let Ok(name) = entry.file_name().into_string() {
                    if let Ok(content) = std::fs::read_to_string(entry.path()) {
                        aliases.push((name, content.trim().to_string()));
                    }
                }
            }
        }

        Ok(aliases)
    }

    // ========== 清理 ==========

    pub fn prune_cache(&self) -> Result<()> {
        let entries = std::fs::read_dir(self.downloads_dir())
            .map_err(JvmzError::Io)?;

        for entry in entries {
            let entry = entry.map_err(JvmzError::Io)?;
            std::fs::remove_file(entry.path()).map_err(JvmzError::Io)?;
        }

        Ok(())
    }

    /// 卸载版本（兼容目录和软链接），返回清理报告
    pub fn uninstall(&self, version_id: &str) -> Result<UninstallReport> {
        let target = self.version_dir(version_id);
        if !target.exists() {
            return Err(JvmzError::VersionNotInstalled(version_id.to_string()));
        }

        let ft = target
            .symlink_metadata()
            .map_err(JvmzError::Io)?
            .file_type();

        let was_symlink = ft.is_symlink();

        if was_symlink {
            std::fs::remove_file(&target).map_err(JvmzError::Io)?;
        } else {
            std::fs::remove_dir_all(&target).map_err(JvmzError::Io)?;
        }

        // 清理下载缓存
        let download = self.download_path(version_id);
        let mut cache_cleaned = false;
        if download.exists() {
            std::fs::remove_file(&download).map_err(JvmzError::Io)?;
            cache_cleaned = true;
        }

        // 如果当前 current 指向该版本，一并清理避免悬挂
        let mut current_cleaned = false;
        if self.current_symlink().exists() {
            if let Ok(cur) = self.current_version() {
                if cur.as_deref() == Some(version_id) {
                    std::fs::remove_file(self.current_symlink()).map_err(JvmzError::Io)?;
                    current_cleaned = true;
                }
            }
        }

        Ok(UninstallReport {
            version_id: version_id.to_string(),
            was_symlink,
            cache_cleaned,
            current_cleaned,
        })
    }
}
