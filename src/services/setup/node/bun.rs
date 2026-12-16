use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct BunInstaller;

impl Installer for BunInstaller {
    fn id(&self) -> &'static str {
        "bun"
    }

    fn name(&self) -> &str {
        "Bun"
    }

    fn group(&self) -> Group {
        Group::Node
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Script("https://bun.sh/install"),
            windows: InstallStep::PowerShell("https://bun.sh/install.ps1"),
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::run_capture("bun", &["--version"])
    }
}
