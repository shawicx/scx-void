use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct WebstormInstaller;

impl Installer for WebstormInstaller {
    fn id(&self) -> &'static str {
        "webstorm"
    }

    fn name(&self) -> &str {
        "WebStorm"
    }

    fn group(&self) -> Group {
        Group::AiIde
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Brew {
                cask: true,
                name: "webstorm",
            },
            windows: InstallStep::Winget("JetBrains.WebStorm"),
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::run_capture("webstorm", &["--version"])
            .or_else(|| detect::macos_app_version("WebStorm"))
    }
}
