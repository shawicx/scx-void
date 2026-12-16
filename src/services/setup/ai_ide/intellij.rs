use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct IntellijIdeaCeInstaller;

impl Installer for IntellijIdeaCeInstaller {
    fn id(&self) -> &'static str {
        "intellij-idea-ce"
    }

    fn name(&self) -> &str {
        "IntelliJ IDEA CE"
    }

    fn group(&self) -> Group {
        Group::AiIde
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Brew {
                cask: true,
                name: "intellij-idea-ce",
            },
            windows: InstallStep::Winget("JetBrains.IntelliJIDEA.Community"),
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::macos_app_version("IntelliJ IDEA CE")
    }
}
