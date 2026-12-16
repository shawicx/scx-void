use crate::errors::ScxVoidError;
use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct PoetryInstaller;

impl Installer for PoetryInstaller {
    fn id(&self) -> &'static str {
        "poetry"
    }

    fn name(&self) -> &str {
        "Poetry"
    }

    fn group(&self) -> Group {
        Group::Python
    }

    fn depends_on(&self) -> &'static [&'static str] {
        // macOS 走 Homebrew(隐式依赖规则补齐);Windows 无 winget 包,经 uv 安装
        #[cfg(target_os = "windows")]
        {
            &["uv"]
        }
        #[cfg(not(target_os = "windows"))]
        {
            &[]
        }
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Brew {
                cask: false,
                name: "poetry",
            },
            windows: InstallStep::Custom,
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::run_capture("poetry", &["--version"])
    }

    fn install(&self) -> Result<(), ScxVoidError> {
        #[cfg(target_os = "macos")]
        {
            self.steps().current().run(self.name())
        }
        #[cfg(target_os = "windows")]
        {
            let uv =
                detect::resolve_bin("uv", &detect::standard_candidate_dirs()).ok_or_else(|| {
                    ScxVoidError::InstallationFailed {
                        component: self.name().to_string(),
                        reason: "未找到 uv,请先安装 uv".to_string(),
                    }
                })?;
            duct::cmd(&uv, ["tool", "install", "poetry"])
                .run()
                .map(|_| ())
                .map_err(|e| ScxVoidError::InstallationFailed {
                    component: self.name().to_string(),
                    reason: e.to_string(),
                })
        }
    }
}
