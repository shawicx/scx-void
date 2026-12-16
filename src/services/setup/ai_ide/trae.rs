use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct TraeInstaller;

impl Installer for TraeInstaller {
    fn id(&self) -> &'static str {
        "trae"
    }

    fn name(&self) -> &str {
        "Trae"
    }

    fn group(&self) -> Group {
        Group::AiIde
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Brew {
                cask: true,
                name: "trae",
            },
            windows: InstallStep::Winget("ByteDance.Trae"),
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::macos_app_version("Trae")
    }
}
