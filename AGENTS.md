# jvmz — JDK 版本管理工具

## 基础命令

```bash
cargo build               # debug 构建
cargo build --release     # release 构建（推荐日常使用）
cargo test                # 运行测试（仅有 version.rs 中的单元测试）
```

二进制名称是 `jvmz`，包名也是 `jvmz`。仓库目录名为 `jdk-mgt` 但内部项目名是 `jvmz`。

## Rust 工具链

- 使用 **edition 2024**（需要 Rust 1.85+，2024 年 10 月稳定）
- 无工作空间、无 feature flags、无 lint/formatter 配置（标准 Rust 项目）
- 日志通过 `RUST_LOG` 环境变量控制（默认 `jvmz=warn`），使用 `tracing` crate

## 架构要点

- 单 crate、单 binary 项目，无 lib 目标
- `main.rs` 手动创建 `tokio::runtime::Runtime`（未使用 `#[tokio::main]` 宏）
- 核心模块：
  - `cli.rs` — clap v4 CLI 定义
  - `cmd/` — 各命令实现（install, use_cmd, current, list, list_remote, add, env_cmd, default_cmd）
  - `adapter.rs` — JDK 发行版适配器（Temurin/Adoptium、Zulu/Azul、Oracle），每个实现 `resolve_download()` 和 `available_releases()`
  - `store.rs` — `~/.jvmz/` 目录管理（安装、切换 symlink、别名、清理）
  - `download.rs` — 下载（indicatif 进度条）、SHA256 校验、tar.gz 解压（`spawn_blocking`）
  - `version.rs` — 版本解析（`distro@version` 语法、LTS 别名、Java 8 的 `1.8` 格式）
  - `error.rs` — thiserror 错误类型

## 关键细节

- **数据目录**：`~/.jvmz/`，包含 `versions/`、`downloads/`、`aliases/` 和 `current` symlink
- **版本切换**：原子 symlink 替换 `~/.jvmz/current → versions/<id>/`
- **Shell 集成**：`eval "$(jvmz env)"` 配置 `PATH` 和 `JAVA_HOME`；`--use-on-cd` 基于 `.java-version` 文件自动切换
- **仅支持 macOS 和 Linux**（`#[cfg(unix)]` `std::os::unix::fs::symlink`）
- 默认发行版为 **Temurin**（Adoptium API）
- **离线优先**：`jvmz use` 先匹配本地已安装版本，匹配不到才请求远程 API 并自动安装

## 测试注意事项

- 仅有 `src/version.rs` 中的单元测试，无集成测试
- 测试不涉及网络或文件系统操作
- 执行 `cargo test` 即可

## 文档与实际代码差异

- `docs/设计文档.md` 部分内容是前瞻性设计（如 `self-update`、`info` 命令、`corretto` 发行版、brew 安装）
- **以实际代码为准**，设计文档仅作参考

### 项目构建产物：

# 清理 target 目录（释放 1.1GB，下次 rebuild）

cargo clean

# 仅清理 debug 产物，保留 release

rm -rf target/debug/
全局 crate 缓存（~/.cargo/registry/）：

- 这些是所有 Rust 项目共享的，不建议频繁清理
- 如需清理：rm -rf ~/.cargo/registry/cache/（下次构建重新下载）
  Rust 工具链（~/.rustup/）：
- 1.3GB 中包含 rustc、rust-std、rust-docs 等组件
- 查看已安装组件：rustup component list --installed
- 你的系统安装了一个工具链：stable-aarch64-apple-darwin（标准配置）
- 这个一般不清理，除非要卸载 Rust：rustup self uninstall
  快速清理建议（如果磁盘紧张）：

# 最安全——只清项目自身编译产物

cargo clean # 释放 ~1.1GB

# 进阶——清理全局包缓存源码但保留压缩包

rm -rf ~/.cargo/registry/src/ # 释放 ~96MB

# 彻底（不保留压缩包）

rm -rf ~/.cargo/registry/ # 释放 ~111MB，下次 build 重下
cargo clean 是最立竿见影的做法，且不影响其他 Rust 项目。
