use crate::errors::ScxVoidError;
use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct NodeInstaller;

impl Installer for NodeInstaller {
    fn id(&self) -> &'static str {
        "node"
    }

    fn name(&self) -> &str {
        "Node.js (LTS)"
    }

    fn group(&self) -> Group {
        Group::Node
    }

    fn recommended(&self) -> bool {
        true
    }

    fn depends_on(&self) -> &'static [&'static str] {
        &["fnm"]
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Custom,
            windows: InstallStep::Custom,
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::run_capture("node", &["--version"])
    }

    fn install(&self) -> Result<(), ScxVoidError> {
        // 子进程无法继承本运行中新写入的 PATH,必须解析 fnm 绝对路径
        let extra = detect::fnm_binary_candidate_dirs();
        let fnm =
            detect::resolve_bin("fnm", &extra).ok_or_else(|| ScxVoidError::InstallationFailed {
                component: self.name().to_string(),
                reason: "未找到 fnm,请先安装 fnm(安装后需重开终端)".to_string(),
            })?;

        duct::cmd(&fnm, ["install", "--lts"]).run().map_err(|e| {
            ScxVoidError::InstallationFailed {
                component: self.name().to_string(),
                reason: e.to_string(),
            }
        })?;

        duct::cmd(&fnm, ["default", "lts-latest"])
            .run()
            .map(|_| ())
            .map_err(|e| ScxVoidError::InstallationFailed {
                component: self.name().to_string(),
                reason: format!("设置默认版本失败: {}", e),
            })
    }
}
