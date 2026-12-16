//! 安装器抽象:分组、声明式安装步骤与 shell 配置工具。
//!
//! 各组件安装器只声明 `steps()`(各平台安装方式)与 `is_installed()`;
//! 复杂安装逻辑(多步、脚本后处理)覆写 `install()`。

use crate::errors::ScxVoidError;
use std::io::{self, BufRead, IsTerminal, Write};

use super::detect;

/// 组件分组(注册顺序即展示顺序)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Group {
    /// 基础工具(Homebrew 等)
    Base,
    /// AI IDE 与 AI 编码工具
    AiIde,
    /// Node.js / 前端工具链
    Node,
    /// Python 工具链
    Python,
    /// Java 工具链
    Java,
    /// Rust 工具链
    Rust,
    /// 本地 AI(Ollama / Hugging Face)
    LocalAi,
    /// 镜像加速
    Mirror,
}

pub const ALL_GROUPS: [Group; 8] = [
    Group::Base,
    Group::AiIde,
    Group::Node,
    Group::Python,
    Group::Java,
    Group::Rust,
    Group::LocalAi,
    Group::Mirror,
];

impl Group {
    pub fn id(&self) -> &'static str {
        match self {
            Group::Base => "base",
            Group::AiIde => "ai-ide",
            Group::Node => "node",
            Group::Python => "python",
            Group::Java => "java",
            Group::Rust => "rust",
            Group::LocalAi => "local-ai",
            Group::Mirror => "mirror",
        }
    }

    pub fn title(&self) -> &'static str {
        match self {
            Group::Base => "基础工具",
            Group::AiIde => "AI IDE",
            Group::Node => "Node.js / 前端",
            Group::Python => "Python",
            Group::Java => "Java",
            Group::Rust => "Rust",
            Group::LocalAi => "本地 AI",
            Group::Mirror => "镜像加速",
        }
    }

    /// 由 ID 反查分组(为后续 CLI 参数保留)
    #[allow(dead_code)]
    pub fn from_id(id: &str) -> Option<Group> {
        ALL_GROUPS.iter().copied().find(|g| g.id() == id)
    }
}

/// 单条安装步骤
#[derive(Debug, Clone, Copy)]
pub enum InstallStep {
    /// Homebrew 安装(cask = true 时加 --cask)
    Brew { cask: bool, name: &'static str },
    /// Windows winget 包 ID
    Winget(&'static str),
    /// 运行指定命令(经 detect::resolve_bin 定位绝对路径)
    Bin {
        bin: &'static str,
        args: &'static [&'static str],
    },
    /// macOS:`curl -fsSL <url> | bash`
    Script(&'static str),
    /// Windows:`irm <url> | iex`
    PowerShell(&'static str),
    /// 复杂安装逻辑,由安装器覆写 install() 实现
    Custom,
    /// 无自动安装通道,仅提示官网
    Manual { url: &'static str },
}

/// 各平台的安装步骤
#[derive(Debug, Clone, Copy)]
pub struct InstallSteps {
    pub macos: InstallStep,
    /// Windows 下经 current() 读取;macOS 构建中仅由测试断言
    #[allow(dead_code)]
    pub windows: InstallStep,
}

impl InstallSteps {
    /// 当前编译平台的安装步骤
    pub fn current(&self) -> &InstallStep {
        #[cfg(target_os = "macos")]
        let step = &self.macos;
        #[cfg(target_os = "windows")]
        let step = &self.windows;
        step
    }
}

impl InstallStep {
    /// 执行安装步骤(子进程继承 stdio,交互命令直接在终端进行)
    pub fn run(&self, component: &str) -> Result<(), ScxVoidError> {
        let failed = |reason: String| ScxVoidError::InstallationFailed {
            component: component.to_string(),
            reason,
        };
        match self {
            InstallStep::Brew { cask, name } => {
                let brew = detect::resolve_brew().ok_or_else(|| {
                    failed("未找到 Homebrew,请先安装 Homebrew(https://brew.sh)".to_string())
                })?;
                let mut args = vec!["install"];
                if *cask {
                    args.push("--cask");
                }
                args.push(name);
                duct::cmd(brew, args)
                    .run()
                    .map(|_| ())
                    .map_err(|e| failed(e.to_string()))
            }
            InstallStep::Winget(id) => duct::cmd("winget", ["install", id])
                .run()
                .map(|_| ())
                .map_err(|e| failed(e.to_string())),
            InstallStep::Bin { bin, args } => {
                let path = detect::resolve_bin(bin, &detect::standard_candidate_dirs())
                    .ok_or_else(|| failed(format!("未找到命令 {},请先安装", bin)))?;
                duct::cmd(path, *args)
                    .run()
                    .map(|_| ())
                    .map_err(|e| failed(e.to_string()))
            }
            InstallStep::Script(url) => {
                let script = format!("curl -fsSL {} | bash", url);
                duct::cmd("bash", ["-c", script.as_str()])
                    .run()
                    .map(|_| ())
                    .map_err(|e| failed(e.to_string()))
            }
            InstallStep::PowerShell(url) => {
                let script = format!("irm {} | iex", url);
                duct::cmd("powershell", ["-c", script.as_str()])
                    .run()
                    .map(|_| ())
                    .map_err(|e| failed(e.to_string()))
            }
            InstallStep::Custom => Err(failed(
                "该组件使用自定义安装逻辑,应覆写 install()".to_string(),
            )),
            InstallStep::Manual { url } => {
                println!("  需手动安装,请访问: {}", url);
                open_url(url);
                Ok(())
            }
        }
    }
}

/// 用系统浏览器打开 URL(仅在交互终端下,避免测试环境误触发)
pub(crate) fn open_url(url: &str) {
    #[cfg(target_os = "macos")]
    if std::io::stdin().is_terminal() {
        let _ = duct::cmd("open", [url]).run();
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = url;
    }
}

/// 安装器统一接口
pub trait Installer: Send + Sync {
    /// 稳定 ID(依赖声明与安装计划使用,kebab-case)
    fn id(&self) -> &'static str;
    /// 展示名(中文)
    fn name(&self) -> &str;
    /// 一句话说明(默认空;为后续 TUI 详情展示保留)
    #[allow(dead_code)]
    fn description(&self) -> &str {
        ""
    }
    /// 所属分组
    fn group(&self) -> Group;
    /// 依赖的组件 ID
    fn depends_on(&self) -> &'static [&'static str] {
        &[]
    }
    /// 新机推荐项(进入分组时默认勾选)
    fn recommended(&self) -> bool {
        false
    }
    /// 各平台声明式安装步骤
    fn steps(&self) -> InstallSteps;
    /// 检测安装状态(返回版本号或标识;None = 未安装)
    fn is_installed(&self) -> Option<String>;
    /// 执行安装;默认执行当前平台的声明式步骤,多步安装器覆写
    fn install(&self) -> Result<(), ScxVoidError> {
        self.steps().current().run(self.name())
    }
}

#[allow(dead_code)]
pub struct ShellConfig;

#[allow(dead_code)]
impl ShellConfig {
    fn default_rc_path() -> Option<std::path::PathBuf> {
        detect::shell_rc_path()
    }

    pub fn append_if_absent(line: &str) -> Result<(), ScxVoidError> {
        let path = Self::default_rc_path().ok_or_else(|| ScxVoidError::ShellConfigError {
            path: "unknown".to_string(),
            reason: "无法确定 Shell 配置文件路径".to_string(),
        })?;

        if path.exists() {
            let file = std::fs::File::open(&path).map_err(|e| ScxVoidError::ShellConfigError {
                path: path.display().to_string(),
                reason: e.to_string(),
            })?;
            let reader = io::BufReader::new(file);
            if reader
                .lines()
                .any(|l| l.map(|l| l.contains(line)).unwrap_or(false))
            {
                return Ok(());
            }
        }

        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|e| ScxVoidError::ShellConfigError {
                path: path.display().to_string(),
                reason: e.to_string(),
            })?;

        writeln!(file, "\n{}", line).map_err(|e| ScxVoidError::ShellConfigError {
            path: path.display().to_string(),
            reason: e.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_id_title_roundtrip() {
        for group in ALL_GROUPS {
            assert_eq!(Group::from_id(group.id()), Some(group));
            assert!(!group.title().is_empty());
        }
        assert_eq!(Group::from_id("no-such-group"), None);
        assert_eq!(Group::AiIde.id(), "ai-ide");
        assert_eq!(Group::LocalAi.title(), "本地 AI");
    }
}
