use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct QoderInstaller;

impl Installer for QoderInstaller {
    fn id(&self) -> &'static str {
        "qoder"
    }

    fn name(&self) -> &str {
        "Qoder"
    }

    fn group(&self) -> Group {
        Group::AiIde
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Brew {
                cask: true,
                name: "qoder",
            },
            windows: InstallStep::Winget("Alibaba.Qoder"),
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::macos_app_version("Qoder")
    }
}
