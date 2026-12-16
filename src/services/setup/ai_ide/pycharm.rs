use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct PycharmCeInstaller;

impl Installer for PycharmCeInstaller {
    fn id(&self) -> &'static str {
        "pycharm-ce"
    }

    fn name(&self) -> &str {
        "PyCharm CE"
    }

    fn group(&self) -> Group {
        Group::AiIde
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Brew {
                cask: true,
                name: "pycharm-ce",
            },
            windows: InstallStep::Winget("JetBrains.PyCharm.Community"),
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::macos_app_version("PyCharm CE")
    }
}
