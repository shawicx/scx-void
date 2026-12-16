//! Homebrew 安装(macOS)。

use crate::errors::ScxVoidError;
use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

#[cfg(target_os = "macos")]
use crate::services::setup::installer::ShellConfig;

pub struct HomebrewInstaller;

impl Installer for HomebrewInstaller {
    fn id(&self) -> &'static str {
        "homebrew"
    }

    fn name(&self) -> &str {
        "Homebrew"
    }

    fn group(&self) -> Group {
        Group::Base
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Custom,
            windows: InstallStep::Manual {
                url: "https://brew.sh",
            },
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::run_capture("brew", &["--version"])
    }

    fn install(&self) -> Result<(), ScxVoidError> {
        #[cfg(target_os = "macos")]
        {
            // 官方安装脚本(需 sudo,继承 stdio 在终端交互)
            duct::cmd(
                "bash",
                [
                    "-c",
                    "curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh | bash",
                ],
            )
            .run()
            .map_err(|e| ScxVoidError::InstallationFailed {
                component: self.name().to_string(),
                reason: e.to_string(),
            })?;
            append_shellenv_if_absent()
        }
        #[cfg(target_os = "windows")]
        {
            self.steps().current().run(self.name())
        }
    }
}

/// 安装后补 `brew shellenv` 到 rc(已存在则跳过)
#[cfg(target_os = "macos")]
fn append_shellenv_if_absent() -> Result<(), ScxVoidError> {
    let brew = detect::resolve_brew().ok_or_else(|| ScxVoidError::InstallationFailed {
        component: "Homebrew".to_string(),
        reason: "安装后未找到 brew 命令".to_string(),
    })?;
    let already = detect::shell_rc_path()
        .map(|rc| detect::file_contains(&rc, "brew shellenv"))
        .unwrap_or(false);
    if already {
        return Ok(());
    }
    ShellConfig::append_if_absent(&format!("eval \"$( {} shellenv)\"", brew.display()))
}
