use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct ZcodeInstaller;

impl Installer for ZcodeInstaller {
    fn id(&self) -> &'static str {
        "zcode"
    }

    fn name(&self) -> &str {
        "ZCode"
    }

    fn group(&self) -> Group {
        Group::AiIde
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Brew {
                cask: true,
                name: "zcode",
            },
            windows: InstallStep::Winget("ZhipuAI.ZCode"),
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::macos_app_version("ZCode")
    }
}
