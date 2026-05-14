use thiserror::Error;

#[derive(Error, Debug)]
pub enum JvmzError {
    #[error("网络请求失败: {0}")]
    Network(#[from] reqwest::Error),

    #[error("IO 操作失败: {0}")]
    Io(#[from] std::io::Error),

    #[error("不支持的版本: {0}")]
    VersionNotSupported(String),

    #[error("版本未安装: {0}\n提示: 运行 jvmz install {0} 安装该版本")]
    VersionNotInstalled(String),

    #[error("不支持的发行版: {0}\n支持以下发行版: temurin, zulu, oracle")]
    DistroNotSupported(String),

    #[error("JDK 发行包校验失败: 期望 {expected}, 实际 {actual}")]
    ChecksumMismatch { expected: String, actual: String },

    #[error("无法确定当前 JDK 版本")]
    NoCurrentVersion,

    #[error("解压失败: {0}")]
    Extraction(String),

    #[error("{0}")]
    Message(String),
}

pub type Result<T> = std::result::Result<T, JvmzError>;
