use crate::error::Result;
use crate::store::InstallStore;
use crate::cli::Shell;

pub fn execute(shell: Option<Shell>, use_on_cd: bool) -> Result<()> {
    let shell = shell.unwrap_or_else(detect_shell);
    let store = InstallStore::new()?;
    let jvmz_home = store.root().to_string_lossy().to_string();
    let current_link = store.current_symlink().to_string_lossy().to_string();

    match shell {
        Shell::Bash => generate_bash(&jvmz_home, &current_link, use_on_cd),
        Shell::Zsh => generate_zsh(&jvmz_home, &current_link, use_on_cd),
        Shell::Fish => generate_fish(&jvmz_home, &current_link, use_on_cd),
    }
}

fn detect_shell() -> Shell {
    // 从 SHELL 环境变量检测
    if let Ok(shell_path) = std::env::var("SHELL") {
        if shell_path.contains("zsh") {
            return Shell::Zsh;
        }
        if shell_path.contains("fish") {
            return Shell::Fish;
        }
    }
    Shell::Bash
}

fn shell_header(jvmz_home: &str, hook: &str) -> String {
    format!(
        r#"# jvmz - JDK 版本管理工具
# 将此脚本添加到 ~/.zshrc 或 ~/.bashrc 中：
#   eval "$(jvmz env)"

export JVMZ_HOME="{}"
export PATH="$JVMZ_HOME/current/bin:$PATH"
export JAVA_HOME="$JVMZ_HOME/current"
{}
"#,
        jvmz_home, hook
    )
}

fn auto_switch_function() -> &'static str {
    r#"
# jvmz 自动切换（纯 Shell 实现，零成本抽象）
__jvmz_auto_switch() {
  [ -f ".java-version" ] || return 0

  local target_version
  target_version="$(head -1 ".java-version" 2>/dev/null)"
  [ -n "$target_version" ] || return 0

  # 版本匹配则跳过（字符串比较，不 fork 子进程）
  case "$JAVA_HOME" in
    *"$target_version"*) return 0 ;;
  esac

  # 只有真正需要切换时才调用 jvmz 二进制
  command jvmz use "$target_version"
}
"#
}

fn generate_bash(jvmz_home: &str, _current_link: &str, use_on_cd: bool) -> Result<()> {
    let hook = if use_on_cd {
        format!(
            "{}{}",
            auto_switch_function(),
            r#"
# 注册 PROMPT_COMMAND 钩子
if [[ :$PROMPT_COMMAND: != *:__jvmz_precmd:* ]]; then
  __jvmz_precmd() { __jvmz_auto_switch; }
  PROMPT_COMMAND="__jvmz_precmd;${PROMPT_COMMAND#;}"
fi
"#
        )
    } else {
        String::new()
    };

    print!("{}", shell_header(jvmz_home, &hook));
    Ok(())
}

fn generate_zsh(jvmz_home: &str, _current_link: &str, use_on_cd: bool) -> Result<()> {
    let hook = if use_on_cd {
        format!(
            "{}{}",
            auto_switch_function(),
            r#"
# 注册 precmd 钩子（Zsh 原生支持）
precmd_functions+=(__jvmz_auto_switch)
"#
        )
    } else {
        String::new()
    };

    print!("{}", shell_header(jvmz_home, &hook));
    Ok(())
}

fn generate_fish(jvmz_home: &str, _current_link: &str, use_on_cd: bool) -> Result<()> {
    let mut output = format!(
        r#"# jvmz - JDK 版本管理工具
set -gx JVMZ_HOME "{}"
set -gx PATH "$JVMZ_HOME/current/bin" $PATH
set -gx JAVA_HOME "$JVMZ_HOME/current"
"#,
        jvmz_home
    );

    if use_on_cd {
        output.push_str(
            r#"
# jvmz 自动切换
function __jvmz_auto_switch --on-variable PWD
  if not test -f ".java-version"
    return 0
  end

  set target_version (head -1 ".java-version" 2>/dev/null)
  if test -z "$target_version"
    return 0
  end

  # 版本匹配则跳过
  string match -q "*$target_version*" "$JAVA_HOME"
  and return 0

  # 需要真正切换
  jvmz use "$target_version"
end
"#,
        );
    }

    print!("{}", output);
    Ok(())
}
