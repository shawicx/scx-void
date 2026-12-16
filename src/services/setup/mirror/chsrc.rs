use crate::errors::ScxVoidError;
use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct ChsrcInstaller;

impl Installer for ChsrcInstaller {
    fn id(&self) -> &'static str {
        "chsrc"
    }

    fn name(&self) -> &str {
        "chsrc (镜像源切换)"
    }

    fn group(&self) -> Group {
        Group::Mirror
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Custom,
            windows: InstallStep::Winget("RubyMetric.chsrc"),
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::run_capture("chsrc", &["--version"])
    }

    fn install(&self) -> Result<(), ScxVoidError> {
        // 换源动作已拆分为独立的 mirror-* 组件,由用户显式勾选;
        // 原 `chsrc set node` 仅对 nvm 生效,不再自动执行
        #[cfg(target_os = "macos")]
        {
            let failed = |reason: String| ScxVoidError::InstallationFailed {
                component: self.name().to_string(),
                reason,
            };
            // 优先走 brew(便于升级);无 brew 时官方脚本装到 ~/.local/bin
            // (不再写 /usr/local/bin,避免需要 sudo)
            if let Some(brew) = detect::resolve_brew() {
                duct::cmd(brew, ["install", "chsrc"])
                    .run()
                    .map(|_| ())
                    .map_err(|e| failed(e.to_string()))
            } else {
                duct::cmd("bash", ["-c", "curl https://chsrc.run/posix | bash"])
                    .run()
                    .map(|_| ())
                    .map_err(|e| failed(e.to_string()))
            }
        }
        #[cfg(target_os = "windows")]
        {
            self.steps().current().run(self.name())
        }
    }
}
