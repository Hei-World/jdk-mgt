use clap::{Parser, Subcommand, ValueEnum};

/// jvmz - JDK 版本管理工具
///
/// 像 fnm 一样管理 Java 版本，轻松切换不同 JDK 版本。
/// 支持 Eclipse Temurin, Azul Zulu, Oracle OpenJDK 发行版。
#[derive(Parser, Debug)]
#[command(
    name = "jvmz",
    version,
    about,
    long_about = "jvmz - JDK 版本管理工具

快速安装、切换和管理 JDK 版本。支持多种 JDK 发行版。

使用示例:
  jvmz install 21                    安装 JDK 21（默认 temurin）
  jvmz install zulu@17               安装 Azul Zulu JDK 17
  jvmz install oracle@21             安装 Oracle OpenJDK 21
  jvmz use 21                        切换到 JDK 21
  jvmz use zulu@17                   切换到 Zulu JDK 17
  jvmz current                       查看当前 JDK 版本
  jvmz ls                            列出已安装版本
  jvmz env                           生成 Shell 环境配置

首次使用:
  eval \"$(jvmz env)\"      配置 Shell 环境（添加到 ~/.zshrc 或 ~/.bashrc）",
    after_help = "项目地址: https://github.com/jvmz/jvmz",
    disable_help_subcommand = true,
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// 安装指定版本的 JDK
    ///
    /// 从远程源下载并安装指定版本的 JDK。
    /// 默认安装 Eclipse Temurin 发行版。
    ///
    /// 示例:
    ///   jvmz install 21
    ///   jvmz install zulu@17
    ///   jvmz install oracle@21
    Install {
        /// 版本号或 发行版@版本号
        ///
        /// 示例: 21, 21.0.7, temurin@21, corretto@17
        version: String,

        /// 强制重新安装（即使已安装）
        #[arg(long, short = 'f')]
        force: bool,
    },

    /// 切换到指定版本的 JDK
    ///
    /// 切换当前终端会话的 JDK 版本。
    /// 如果版本未安装，会自动安装。
    ///
    /// 示例:
    ///   jvmz use 21
    ///   jvmz use temurin@21
    Use {
        /// 版本号或 发行版@版本号
        version: String,
    },

    /// 显示当前使用的 JDK 信息
    Current,

    /// 列出已安装的 JDK 版本
    #[command(name = "ls", aliases = &["list"])]
    List {
        /// 显示不包含版本路径
        #[arg(long)]
        short: bool,
    },

    /// 列出可安装的远程版本
    #[command(name = "ls-remote", aliases = &["list-remote", "remote"])]
    ListRemote {
        /// 指定发行版
        #[arg(long)]
        distro: Option<String>,

        /// 仅显示 LTS 版本
        #[arg(long)]
        lts: bool,
    },

    /// 设置默认 JDK 版本
    Default {
        /// 版本号
        version: String,
    },

    /// 为版本创建别名
    Alias {
        /// 别名名称
        name: String,
        /// 目标版本号
        version: String,
    },

    /// 删除别名
    #[command(name = "unalias")]
    Unalias {
        /// 别名名称
        name: String,
    },

    /// 添加本地已有的 JDK 目录到管理
    ///
    /// 将本地已经下载或解压好的 JDK 目录导入到 jvmz 的管理中。
    /// 之后可以使用 jvmz use 切换到此版本。
    ///
    /// 示例:
    ///   jvmz add /Library/Java/JavaVirtualMachines/jdk-21.jdk/Contents/Home
    ///   jvmz add ./jdk-17 --name my-jdk-17
    Add {
        /// JDK 目录路径（需包含 bin/java）
        path: String,

        /// 自定义名称（可选，默认自动检测版本号）
        #[arg(long, short)]
        name: Option<String>,
    },

    /// 卸载指定版本的 JDK
    #[command(name = "uninstall", aliases = &["remove"])]
    Uninstall {
        /// 版本号或 version_id（如 local-17.0.16）
        version: String,
    },

    /// 生成 Shell 环境配置
    ///
    /// 生成用于配置 PATH 和 JAVA_HOME 的 Shell 脚本。
    /// 添加到 ~/.zshrc 或 ~/.bashrc 中。
    ///
    /// 示例:
    ///   eval "$(jvmz env)"
    ///   eval "$(jvmz env --use-on-cd)"
    ///   jvmz env --shell zsh --use-on-cd
    #[command(name = "env")]
    Env {
        /// 目标 Shell 类型
        #[arg(long, value_enum)]
        shell: Option<Shell>,

        /// 启用目录自动切换（进入有 .java-version 的目录时自动切换版本）
        #[arg(long)]
        use_on_cd: bool,
    },

    /// 清理下载缓存
    Prune,

    /// 生成 Shell 自动补全脚本
    Completions {
        /// Shell 类型
        #[arg(value_enum)]
        shell: Shell,
    },

    /// 使用指定版本执行命令
    Exec {
        /// 版本号
        version: String,
        /// 要执行的命令和参数
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        command: Vec<String>,
    },
}

#[derive(Debug, Clone, ValueEnum)]
pub enum Shell {
    Bash,
    Zsh,
    Fish,
}
