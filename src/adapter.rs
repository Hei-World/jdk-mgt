use crate::error::{JvmzError, Result};
use crate::version::{Arch, Os};
use serde::Deserialize;

/// JDK 发行包下载信息
#[derive(Debug, Clone)]
pub struct DownloadInfo {
    pub url: String,
    pub checksum: String,
    pub version: String,
}

/// 功能版本发布信息
#[derive(Debug, Clone)]
pub struct FeatureRelease {
    pub feature_version: u64,
    pub is_lts: bool,
}

/// JDK 发行版枚举
#[derive(Debug, Clone)]
pub enum Distribution {
    Temurin,
    Zulu,
    Oracle,
    Local,
}

impl Distribution {
    pub fn from_name(name: &str) -> Result<Self> {
        match name.to_lowercase().as_str() {
            "temurin" | "adoptium" => Ok(Distribution::Temurin),
            "zulu" | "azul" => Ok(Distribution::Zulu),
            "oracle" | "oracle-openjdk" => Ok(Distribution::Oracle),
            "local" => Ok(Distribution::Local),
            _ => Err(JvmzError::DistroNotSupported(name.to_string())),
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Distribution::Temurin => "temurin",
            Distribution::Zulu => "zulu",
            Distribution::Oracle => "oracle",
            Distribution::Local => "local",
        }
    }

    pub async fn available_releases(&self) -> Result<Vec<FeatureRelease>> {
        match self {
            Distribution::Temurin => TemurinAdapter::available_releases().await,
            Distribution::Zulu => ZuluAdapter::available_releases().await,
            Distribution::Oracle => OracleAdapter::available_releases(),
            Distribution::Local => {
                Err(JvmzError::Message("本地 JDK 没有可安装的远程版本".to_string()))
            }
        }
    }

    pub async fn resolve_download(
        &self,
        feature_version: u64,
        arch: &Arch,
        os: &Os,
    ) -> Result<DownloadInfo> {
        match self {
            Distribution::Temurin => TemurinAdapter::resolve_download(feature_version, arch, os).await,
            Distribution::Zulu => ZuluAdapter::resolve_download(feature_version, arch, os).await,
            Distribution::Oracle => OracleAdapter::resolve_download(feature_version, arch, os).await,
            Distribution::Local => {
                Err(JvmzError::Message("本地 JDK 不支持远程下载".to_string()))
            }
        }
    }
}

// ==================== Temurin (Adoptium) ====================

#[derive(Deserialize, Debug)]
struct AvailableReleasesResponse {
    available_releases: Vec<u64>,
    #[allow(dead_code)]
    most_recent_feature_release: u64,
    most_recent_lts: u64,
}

#[derive(Deserialize, Debug)]
struct TemurinAssetResponse {
    release_name: String,
    binaries: Vec<TemurinBinaryInfo>,
}

#[derive(Deserialize, Debug)]
struct TemurinBinaryInfo {
    architecture: String,
    image_type: String,
    os: String,
    package: TemurinPackageInfo,
}

#[derive(Deserialize, Debug)]
struct TemurinPackageInfo {
    link: String,
    checksum: String,
}

struct TemurinAdapter;

impl TemurinAdapter {
    const API_BASE: &'static str = "https://api.adoptium.net/v3";

    fn api_url(path: &str) -> String {
        format!("{}{}", Self::API_BASE, path)
    }

    async fn available_releases() -> Result<Vec<FeatureRelease>> {
        let url = Self::api_url("/info/available_releases");
        let resp: AvailableReleasesResponse = reqwest::get(&url)
            .await
            .map_err(JvmzError::Network)?
            .json()
            .await
            .map_err(JvmzError::Network)?;

        let lts_version = resp.most_recent_lts;
        let mut releases: Vec<FeatureRelease> = resp
            .available_releases
            .into_iter()
            .map(|v| FeatureRelease {
                feature_version: v,
                is_lts: v == 8 || v == 11 || v == 17 || v == 21 || v == lts_version,
            })
            .collect();
        releases.sort_by(|a, b| b.feature_version.cmp(&a.feature_version));
        Ok(releases)
    }

    async fn resolve_download(feature_version: u64, arch: &Arch, os: &Os) -> Result<DownloadInfo> {
        let url = Self::api_url(&format!(
            "/assets/feature_releases/{}/ga?architecture={}&image_type=jdk&os={}&page=0&page_size=1&project=jdk&sort_method=DEFAULT&sort_order=DESC&vendor=eclipse",
            feature_version, arch.as_adoptium_str(), os.as_adoptium_str()
        ));

        let resp: Vec<TemurinAssetResponse> = reqwest::get(&url)
            .await
            .map_err(JvmzError::Network)?
            .json()
            .await
            .map_err(JvmzError::Network)?;

        let asset = resp.into_iter().next().ok_or_else(|| {
            JvmzError::VersionNotSupported(format!(
                "JDK {} 没有可用的构建 (os={}, arch={})",
                feature_version, os.as_adoptium_str(), arch.as_adoptium_str()
            ))
        })?;

        let binary = asset.binaries.into_iter().find(|b| {
            b.architecture == arch.as_adoptium_str()
                && b.os == os.as_adoptium_str()
                && b.image_type == "jdk"
        }).ok_or_else(|| {
            JvmzError::Message(format!(
                "未找到匹配的 JDK 构建: version={}, os={}, arch={}",
                feature_version, os.as_adoptium_str(), arch.as_adoptium_str()
            ))
        })?;

        let full_version = asset
            .release_name
            .strip_prefix("jdk-")
            .unwrap_or(&asset.release_name)
            .to_string();

        Ok(DownloadInfo {
            url: binary.package.link,
            checksum: binary.package.checksum,
            version: full_version,
        })
    }
}

// ==================== Azul Zulu ====================

#[derive(Deserialize, Debug)]
struct AzulBundleResponse {
    url: String,
    #[serde(default)]
    sha256_hash: String,
    name: String,
    #[serde(default)]
    java_version: Option<Vec<u64>>,
    #[serde(default)]
    jdk_version: Option<Vec<u64>>,
}

struct ZuluAdapter;

impl ZuluAdapter {
    const API_BASE: &'static str = "https://api.azul.com/zulu/download/community/v1.0/bundles/latest/";

    fn os_str(os: &Os) -> &'static str {
        match os {
            Os::Mac => "macos",
            Os::Linux => "linux",
        }
    }

    fn arch_str(arch: &Arch) -> &'static str {
        match arch {
            Arch::Aarch64 => "aarch64",
            Arch::X64 => "x86",
        }
    }

    async fn available_releases() -> Result<Vec<FeatureRelease>> {
        // Azul API 没有简洁的版本列表，使用内置映射
        let lts = vec![21, 17, 11, 8];
        let all = vec![25, 24, 23, 22, 21, 20, 19, 18, 17, 16, 15, 14, 13, 12, 11, 10, 9, 8];
        let mut releases: Vec<FeatureRelease> = all.into_iter()
            .map(|v| FeatureRelease { feature_version: v, is_lts: lts.contains(&v) })
            .collect();
        releases.sort_by(|a, b| b.feature_version.cmp(&a.feature_version));
        Ok(releases)
    }

    async fn resolve_download(feature_version: u64, arch: &Arch, os: &Os) -> Result<DownloadInfo> {
        let url = format!(
            "{}?java_version={}&os={}&arch={}&ext=tar.gz&javafx=false&bundle_type=jdk",
            Self::API_BASE, feature_version, Self::os_str(os), Self::arch_str(arch)
        );

        let resp: AzulBundleResponse = reqwest::get(&url)
            .await
            .map_err(|e| {
                JvmzError::VersionNotSupported(format!(
                    "Zulu JDK {} 没有可用的构建 (os={}, arch={}): {}",
                    feature_version, Self::os_str(os), Self::arch_str(arch), e
                ))
            })?
            .json()
            .await
            .map_err(|e| {
                JvmzError::VersionNotSupported(format!(
                    "Zulu JDK {} 响应解析失败 (os={}, arch={}): {}",
                    feature_version, Self::os_str(os), Self::arch_str(arch), e
                ))
            })?;

        // 从 jdk_version 或 java_version 中提取版本号
        let version = resp.jdk_version
            .or(resp.java_version)
            .map(|v| v.iter().map(|n| n.to_string()).collect::<Vec<_>>().join("."))
            .unwrap_or_else(|| feature_version.to_string());

        Ok(DownloadInfo {
            url: resp.url,
            checksum: resp.sha256_hash,
            version,
        })
    }
}

// ==================== Oracle JDK ====================

struct OracleAdapter;

impl OracleAdapter {
    fn os_str(os: &Os) -> &'static str {
        match os {
            Os::Mac => "macos",
            Os::Linux => "linux",
        }
    }

    fn arch_str(arch: &Arch) -> &'static str {
        match arch {
            Arch::Aarch64 => "aarch64",
            Arch::X64 => "x64",
        }
    }

    fn available_releases() -> Result<Vec<FeatureRelease>> {
        // Oracle 提供 JDK 17+ 的免费构建
        let lts = vec![21, 17];
        let all = vec![25, 24, 23, 22, 21, 20, 19, 18, 17];
        let mut releases: Vec<FeatureRelease> = all.into_iter()
            .map(|v| FeatureRelease { feature_version: v, is_lts: lts.contains(&v) })
            .collect();
        releases.sort_by(|a, b| b.feature_version.cmp(&a.feature_version));
        Ok(releases)
    }

    async fn resolve_download(feature_version: u64, arch: &Arch, os: &Os) -> Result<DownloadInfo> {
        let arch_s = Self::arch_str(arch);
        let os_s = Self::os_str(os);

        let url = format!(
            "https://download.oracle.com/java/{}/latest/jdk-{}_{}-{}_bin.tar.gz",
            feature_version, feature_version, os_s, arch_s
        );
        let checksum_url = format!("{}.sha256", url);

        let checksum = Self::fetch_checksum(&checksum_url).await.unwrap_or_default();

        Ok(DownloadInfo {
            url,
            checksum,
            version: feature_version.to_string(),
        })
    }

    async fn fetch_checksum(url: &str) -> Option<String> {
        reqwest::get(url).await.ok()?.text().await.ok().map(|s| {
            s.split_whitespace().next().unwrap_or("").to_string()
        })
    }
}
