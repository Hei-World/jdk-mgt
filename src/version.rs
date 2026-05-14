use crate::error::{JvmzError, Result};
use std::str::FromStr;

/// JDK 发行版枚举
#[derive(Debug, Clone, PartialEq)]
pub enum Distro {
    Temurin,
    Zulu,
    Oracle,
    Local,
}

impl Distro {
    pub fn as_str(&self) -> &'static str {
        match self {
            Distro::Temurin => "temurin",
            Distro::Zulu => "zulu",
            Distro::Oracle => "oracle",
            Distro::Local => "local",
        }
    }
}

impl FromStr for Distro {
    type Err = JvmzError;

    fn from_str(s: &str) -> Result<Self> {
        match s.to_lowercase().as_str() {
            "temurin" | "adoptium" | "adoptopenjdk" => Ok(Distro::Temurin),
            "zulu" | "azul" => Ok(Distro::Zulu),
            "oracle" | "oracle-openjdk" => Ok(Distro::Oracle),
            "local" => Ok(Distro::Local),
            _ => Err(JvmzError::DistroNotSupported(s.to_string())),
        }
    }
}

/// 用户输入的版本规范
#[derive(Debug, Clone)]
pub enum VersionSpec {
    /// 仅版本号: "21", "21.0.7", "21.0.7+9"
    Plain(String),
    /// 带发行版: "corretto@17"
    WithDistro {
        distro: Distro,
        version: String,
    },
}

impl VersionSpec {
    pub fn parse(input: &str) -> Result<Self> {
        let input = input.trim();

        if let Some(at_pos) = input.find('@') {
            let distro_part = &input[..at_pos];
            let version_part = &input[at_pos + 1..];
            let distro: Distro = distro_part.parse()?;
            Ok(VersionSpec::WithDistro {
                distro,
                version: version_part.to_string(),
            })
        } else {
            Ok(VersionSpec::Plain(input.to_string()))
        }
    }

    /// 解析版本规范，返回 (发行版, 版本字符串)
    pub fn resolve(&self) -> Result<(Distro, String)> {
        match self {
            VersionSpec::Plain(v) => Ok((Distro::Temurin, v.clone())),
            VersionSpec::WithDistro { distro, version } => {
                Ok((distro.clone(), version.clone()))
            }
        }
    }
}

/// 版本解析器
pub struct VersionResolver;

impl VersionResolver {
    /// 将用户输入的版本号解析为具体版本号
    /// "21" → "21" (feature version, 需要进一步 resolve)
    /// "21.0.7" → "21.0.7"
    /// "21.0.7+9" → "21.0.7+9"
    /// "lts" → "21" (当前 LTS)
    /// "8" → "8" (legacy, 按 feature version 处理)
    pub fn normalize(input: &str) -> String {
        let input = input.trim().to_lowercase();

        // LTS 别名
        match input.as_str() {
            "lts" => return "21".to_string(),
            _ => {}
        }

        // 纯数字 → feature version
        if input.chars().all(|c| c.is_ascii_digit()) {
            return input;
        }

        input
    }

    /// 从完整版本字符串中提取主版本号
    /// "21.0.7+9" → 21
    /// "21" → 21
    /// "1.8" → 8
    /// "1.8.0_302" → 8
    pub fn feature_version(version_str: &str) -> u64 {
        let v = version_str.trim();

        // 处理 Java 8 格式 "1.8.x" 或 "1.8"
        if v.starts_with("1.") {
            let rest = v.strip_prefix("1.").unwrap_or("");
            // "8" → 8, "8.0_302" → 8
            if let Some(dot) = rest.find('.') {
                if let Ok(n) = rest[..dot].parse::<u64>() {
                    return n;
                }
            }
            // "8" → 8 (没有子版本号)
            if let Ok(n) = rest.parse::<u64>() {
                return n;
            }
            return 8; // 默认 Java 8
        }

        // 标准格式 "21.0.7+9" 或 "21"
        if let Some(dot) = v.find('.') {
            v[..dot].parse::<u64>().unwrap_or(0)
        } else if let Some(plus) = v.find('+') {
            v[..plus].parse::<u64>().unwrap_or(0)
        } else {
            v.parse::<u64>().unwrap_or(0)
        }
    }

}

// 支持的架构和操作系统
#[derive(Debug, Clone, PartialEq)]
pub enum Arch {
    X64,
    Aarch64,
}

impl Arch {
    pub fn current() -> Self {
        if cfg!(target_arch = "aarch64") {
            Arch::Aarch64
        } else {
            Arch::X64
        }
    }

    pub fn as_adoptium_str(&self) -> &'static str {
        match self {
            Arch::X64 => "x64",
            Arch::Aarch64 => "aarch64",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Os {
    Mac,
    Linux,
}

impl Os {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Os::Mac
        } else {
            Os::Linux
        }
    }

    pub fn as_adoptium_str(&self) -> &'static str {
        match self {
            Os::Mac => "mac",
            Os::Linux => "linux",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_spec_parse() {
        let spec = VersionSpec::parse("21").unwrap();
        assert!(matches!(spec, VersionSpec::Plain(_)));

        let spec = VersionSpec::parse("temurin@17").unwrap();
        assert!(matches!(spec, VersionSpec::WithDistro { .. }));
    }

    #[test]
    fn test_feature_version() {
        assert_eq!(VersionResolver::feature_version("21.0.7+9"), 21);
        assert_eq!(VersionResolver::feature_version("21"), 21);
        assert_eq!(VersionResolver::feature_version("1.8.0_302"), 8);
        assert_eq!(VersionResolver::feature_version("17.0.12"), 17);
    }

    #[test]
    fn test_normalize_lts() {
        assert_eq!(VersionResolver::normalize("lts"), "21");
        assert_eq!(VersionResolver::normalize("21"), "21");
    }
}
