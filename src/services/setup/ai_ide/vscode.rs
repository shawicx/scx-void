use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct VscodeInstaller;

impl Installer for VscodeInstaller {
    fn id(&self) -> &'static str {
        "vscode"
    }

    fn name(&self) -> &str {
        "Visual Studio Code"
    }

    fn group(&self) -> Group {
        Group::AiIde
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Brew {
                cask: true,
                name: "visual-studio-code",
            },
            windows: InstallStep::Winget("Microsoft.VisualStudioCode"),
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::run_capture("code", &["--version"])
            .and_then(|v| v.lines().next().map(|l| l.trim().to_string()))
            .filter(|s| !s.is_empty())
            .or_else(|| detect::macos_app_version("Visual Studio Code"))
    }
}
