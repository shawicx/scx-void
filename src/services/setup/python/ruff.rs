use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct RuffInstaller;

impl Installer for RuffInstaller {
    fn id(&self) -> &'static str {
        "ruff"
    }

    fn name(&self) -> &str {
        "Ruff"
    }

    fn group(&self) -> Group {
        Group::Python
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Brew {
                cask: false,
                name: "ruff",
            },
            windows: InstallStep::Winget("astral-sh.ruff"),
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::run_capture("ruff", &["--version"])
    }
}
