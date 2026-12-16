//! Hugging Face 镜像(不依赖 chsrc,写 HF_ENDPOINT 环境变量)。

use crate::errors::ScxVoidError;
use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

#[cfg(target_os = "macos")]
use crate::services::setup::installer::ShellConfig;

const HF_MIRROR_ENDPOINT: &str = "https://hf-mirror.com";

pub struct HfMirrorInstaller;

impl Installer for HfMirrorInstaller {
    fn id(&self) -> &'static str {
        "hf-mirror"
    }

    fn name(&self) -> &str {
        "Hugging Face 镜像(hf-mirror)"
    }

    fn group(&self) -> Group {
        Group::Mirror
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Custom,
            windows: InstallStep::Custom,
        }
    }

    fn is_installed(&self) -> Option<String> {
        if let Ok(v) = std::env::var("HF_ENDPOINT") {
            return Some(v);
        }
        let rc = detect::shell_rc_path()?;
        detect::file_contains(&rc, "HF_ENDPOINT").then(|| "已配置".to_string())
    }

    fn install(&self) -> Result<(), ScxVoidError> {
        let line = format!("export HF_ENDPOINT={}", HF_MIRROR_ENDPOINT);
        #[cfg(target_os = "macos")]
        {
            ShellConfig::append_if_absent(&line)
        }
        #[cfg(target_os = "windows")]
        {
            duct::cmd("setx", ["HF_ENDPOINT", HF_MIRROR_ENDPOINT])
                .run()
                .map(|_| ())
                .map_err(|e| ScxVoidError::InstallationFailed {
                    component: self.name().to_string(),
                    reason: e.to_string(),
                })
        }
    }
}
