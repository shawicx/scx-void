use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct ZedInstaller;

impl Installer for ZedInstaller {
    fn id(&self) -> &'static str {
        "zed"
    }

    fn name(&self) -> &str {
        "Zed"
    }

    fn group(&self) -> Group {
        Group::AiIde
    }

    fn recommended(&self) -> bool {
        true
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Script("https://zed.dev/install.sh"),
            windows: InstallStep::Winget("ZedIndustries.Zed"),
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::run_capture("zed", &["--version"]).or_else(|| detect::macos_app_version("Zed"))
    }
}
