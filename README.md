# jvmz — JDK 版本管理工具

> 像 fnm 一样管理 Java 版本，终端下一键切换 JDK，解决 AI 编程时的环境不匹配问题。

---

## 功能一览

| 命令 | 说明 | 示例 |
|------|------|------|
| `install` | 在线下载并安装 JDK | `jvmz install 21` / `jvmz install zulu@17` |
| `use` | 切换当前终端 JDK 版本 | `jvmz use 21` / `jvmz use local-17.0.16` |
| `current` | 查看当前 JDK 信息 | `jvmz current` |
| `ls` | 列出已安装版本 | `jvmz ls` / `jvmz ls --short` |
| `ls-remote` | 查看可在线安装的版本 | `jvmz ls-remote` / `jvmz ls-remote --distro zulu` |
| `add` | 导入本地已有的 JDK（软链接） | `jvmz add /path/to/jdk/Home` |
| `remove` | 删除已安装/添加的版本 | `jvmz remove local-17.0.16` |
| `uninstall` | `remove` 的别名 | `jvmz uninstall 21` |
| `default` | 设置默认 JDK 版本 | `jvmz default 21` |
| `alias` | 创建版本别名 | `jvmz alias my17 local-17.0.16` |
| `unalias` | 删除别名 | `jvmz unalias my17` |
| `env` | 生成 Shell 环境配置 | `eval "$(jvmz env)"` |
| `completions` | 生成自动补全脚本 | `jvmz completions zsh` |
| `exec` | 用指定版本执行命令 | `jvmz exec 21 -- java -version` |
| `prune` | 清理下载缓存 | `jvmz prune` |

---

## 支持的 JDK 发行版

| 发行版 | 标识符 | 数据源 | 安装示例 |
|--------|--------|--------|---------|
| Eclipse Temurin | `temurin`（默认） | Adoptium API | `jvmz install 21` |
| Azul Zulu | `zulu` / `azul` | Azul 官方 API | `jvmz install zulu@17` |
| Oracle JDK | `oracle` / `oracle-openjdk` | Oracle CDN | `jvmz install oracle@21` |
| 本地已有 JDK | `local` | 本地文件系统 | `jvmz add /path/jdk` |

### 版本语法

```
21                  → JDK 21 最新版（默认 temurin）
zulu@17             → Zulu JDK 17
oracle@21           → Oracle JDK 21
local-17.0.16       → 本地添加的版本（use/remove 时使用）
temurin@21          → 明确指定发行版
```

---

## 安装

### 方式一：直接使用编译好的二进制

```bash
# 下载对应平台的 release 版本
chmod +x jvmz
./jvmz --help
```

### 方式二：从源码编译

```bash
# 需要 Rust 工具链
git clone <repo-url>
cd jvmz
cargo build --release
./target/release/jvmz --help
```

### 首次配置（Shell 集成）

```bash
# 将 jvmz 放到 PATH
cp ./target/release/jvmz /usr/local/bin/

# 在 ~/.zshrc 或 ~/.bashrc 中添加（只需一次）
eval "$(jvmz env)"

# 如需目录自动切换功能（默认关闭）
eval "$(jvmz env --use-on-cd)"

# 重新加载配置
source ~/.zshrc
```

Shell 环境配置成功后：
- `PATH` 自动包含 `~/.jvmz/current/bin`
- `JAVA_HOME` 自动指向 `~/.jvmz/current`
- `jvmz use` 切换版本后，`java` 和 `JAVA_HOME` 立即生效

---

## 使用指南

### 1. 添加本地已有的 JDK

如果你系统中已经有安装好的 JDK，可以用 `add` 命令把它纳入 jvmz 管理：

```bash
# macOS
jvmz add /Library/Java/JavaVirtualMachines/jdk-21.jdk/Contents/Home

# 或从其他位置
jvmz add /Users/xxx/Downloads/jdk-21/Contents/Home

# 自动检测版本号并创建软链接（零拷贝）
```

`add` 会创建**软链接**到 `~/.jvmz/versions/`，不会复制文件，不占用额外磁盘空间。删除时也只删链接，原始文件不受影响。

### 2. 在线下载并安装

```bash
# 查看可安装版本
jvmz ls-remote
jvmz ls-remote --distro zulu
jvmz ls-remote -lts

# 安装（自动适配当前系统架构）
jvmz install 21                  # 默认 Temurin
jvmz install zulu@17             # Azul Zulu
jvmz install oracle@21           # Oracle JDK

# 强制重装
jvmz install 21 --force
```

下载流程：
1. 查询源 API 获取下载地址
2. 显示进度条下载
3. SHA256 校验文件完整性
4. 自动解压到 `~/.jvmz/versions/`

### 3. 切换版本

```bash
# 多种写法，按优先级匹配
jvmz use 21                # 匹配本地或远程的最新 JDK 21
jvmz use 17.0.16            # 精确匹配版本号
jvmz use local-17.0.16      # 使用 version_id 精确切换
jvmz use zulu@17            # 使用发行版语法

# 版本不存在时自动下载安装
```

切换机制：原子更新 `~/.jvmz/current` 软链接，毫秒级完成。

### 4. 查看信息

```bash
jvmz current        # 当前 JDK 信息
jvmz ls             # 所有已安装版本（* 标记当前版本）
jvmz ls --short     # 仅显示版本名
```

### 5. 删除版本

```bash
# 删除本地添加的（仅移除软链接，原始文件保留）
jvmz remove local-17.0.16

# 卸载在线安装的（彻底删除目录 + 下载缓存）
jvmz remove temurin-21.0.7

# remove 是 uninstall 的别名
jvmz uninstall 21
```

### 6. 别名

```bash
jvmz alias my17 local-17.0.16
jvmz alias lts 21
jvmz unalias my17
```

### 7. 指定版本执行命令

```bash
jvmz exec 21 -- java -version
jvmz exec zulu@17 -- mvn clean install
```

### 8. 自动补全

```bash
# 生成补全脚本并添加到 Shell 配置
jvmz completions zsh > ~/.zsh-completions/_jvmz
jvmz completions bash > /etc/bash_completion.d/jvmz
jvmz completions fish > ~/.config/fish/completions/jvmz.fish
```

---

## 目录结构

```
~/.jvmz/                          ← 所有数据目录
├── current → versions/temurin-21.0.7+9   ← 当前版本软链接
├── versions/                      ← 已安装的 JDK
│   ├── temurin-21.0.7+9/         ← 在线下载（完整目录）
│   ├── zulu-21.0.11/             ← 在线下载（完整目录）
│   └── local-17.0.16             ← 本地添加（软链接指向原路径）
├── downloads/                    ← 下载缓存（可清理）
│   └── temurin-21.0.7+9.tar.gz
└── aliases/                      ← 别名
    └── default → "temurin-21.0.7+9"
```

---

## 架构设计

### 版本切换原理

```
jvmz use 21
  → 更新 ~/.jvmz/current 软链接指向 ~/.jvmz/versions/temurin-21.0.7+9/
  → PATH 中的 ~/.jvmz/current/bin 自动解析到新版本
  → JAVA_HOME 同理指向 ~/.jvmz/current
  → 整个过程原子操作，毫秒级完成
```

### 离线优先策略

`jvmz use` 命令优先匹配本地已安装版本：

```
jvmz use 17
  → 1. 检查本地 ~/.jvmz/versions/ 中是否有包含 "17" 的版本
  → 2. 有 → 直接切换（无需网络）
  → 3. 无 → 走 API 查询 + 自动下载安装
```

### 冲突检测

`jvmz install` 时自动检测本地是否存在同主版本的 JDK：

```
jvmz install 17
  ⚠ 本地已有 JDK 17 版本: local-17.0.16
  是否继续下载并安装？[y/N]
```

---

## 常见问题

### `java --version` 报错 "Unrecognized option"

JDK 8 不支持 `--version`，使用 `-version`：

```bash
jvmz use 1.8
java -version    # 正确
java --version   # JDK 8 不支持
```

### 切换版本后 `java` 命令没变

需要先配置 Shell 环境：

```bash
# 检查是否已配置
echo $JAVA_HOME

# 如果没有指向 ~/.jvmz/current，添加配置
eval "$(jvmz env)"

# 然后重新切换
jvmz use 21
java -version
```

### 删除本地添加的版本会删除原始文件吗？

**不会。** `jvmz remove local-xxx` 只移除软链接，原始 JDK 文件完整保留。

### 在线安装的版本如何彻底清理？

`jvmz remove temurin-21.0.7` 会删除：
- 版本目录 `~/.jvmz/versions/temurin-21.0.7/`
- 下载缓存 `~/.jvmz/downloads/temurin-21.0.7.tar.gz`
- 如果该版本是当前版本，还会清理 `current` 软链接

---

## 技术栈

| 分类 | 技术选型 |
|------|---------|
| 语言 | Rust (edition 2021) |
| CLI 框架 | clap v4 |
| 异步运行时 | tokio |
| HTTP 客户端 | reqwest |
| 进度条 | indicatif |
| 压缩处理 | flate2 + tar |
| 错误处理 | thiserror |
| Shell 补全 | clap_complete |
| 序列化 | serde + serde_json |

---

## 开发

```bash
# 编译（debug）
cargo build

# 编译（release，推荐日常使用）
cargo build --release

# 运行测试
cargo test

# 运行
./target/release/jvmz --help
```
