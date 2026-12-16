use crate::errors::ScxVoidError;
use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

#[cfg(target_os = "macos")]
use crate::services::setup::installer::ShellConfig;

pub struct FnmInstaller;

impl Installer for FnmInstaller {
    fn id(&self) -> &'static str {
        "fnm"
    }

    fn name(&self) -> &str {
        "fnm (Fast Node Manager)"
    }

    fn group(&self) -> Group {
        Group::Node
    }

    fn recommended(&self) -> bool {
        true
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            // 官方脚本默认走 brew(无 brew 时脚本退出),还需追加 rc 初始化行,
            // 声明式步骤无法表达,保持自定义实现
            macos: InstallStep::Custom,
            windows: InstallStep::Winget("Schniz.fnm"),
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::run_capture("fnm", &["--version"])
    }

    fn install(&self) -> Result<(), ScxVoidError> {
        #[cfg(target_os = "macos")]
        {
            let failed = |reason: String| ScxVoidError::InstallationFailed {
                component: self.name().to_string(),
                reason,
            };
            duct::cmd(
                "bash",
                ["-c", "curl -fsSL https://fnm.vercel.app/install | bash"],
            )
            .run()
            .map_err(|e| failed(e.to_string()))?;
            ShellConfig::append_if_absent("eval \"$(fnm env --use-on-cd)\"")
        }
        #[cfg(target_os = "windows")]
        {
            self.steps().current().run(self.name())
        }
    }
}
