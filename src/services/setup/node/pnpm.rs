use crate::errors::ScxVoidError;
use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct PnpmInstaller;

impl Installer for PnpmInstaller {
    fn id(&self) -> &'static str {
        "pnpm"
    }

    fn name(&self) -> &str {
        "pnpm"
    }

    fn group(&self) -> Group {
        Group::Node
    }

    fn recommended(&self) -> bool {
        true
    }

    fn depends_on(&self) -> &'static [&'static str] {
        &["node"]
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Custom,
            windows: InstallStep::Custom,
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::run_capture("pnpm", &["--version"])
    }

    fn install(&self) -> Result<(), ScxVoidError> {
        // npm 可能在 fnm 数据目录而非 PATH(本运行内新装的 Node 不会出现在
        // 当前进程 PATH 上,需等新终端的 fnm env 求值后才可见)
        let npm = detect::resolve_bin("npm", &[])
            .or_else(detect::fnm_default_npm)
            .ok_or_else(|| ScxVoidError::InstallationFailed {
                component: self.name().to_string(),
                reason: "未找到 npm,请确认 Node.js 已安装(必要时重开终端)".to_string(),
            })?;

        duct::cmd(&npm, ["install", "-g", "pnpm"])
            .run()
            .map(|_| ())
            .map_err(|e| ScxVoidError::InstallationFailed {
                component: self.name().to_string(),
                reason: e.to_string(),
            })
    }
}
