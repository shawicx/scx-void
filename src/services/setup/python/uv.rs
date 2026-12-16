use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct UvInstaller;

impl Installer for UvInstaller {
    fn id(&self) -> &'static str {
        "uv"
    }

    fn name(&self) -> &str {
        "uv"
    }

    fn group(&self) -> Group {
        Group::Python
    }

    fn recommended(&self) -> bool {
        true
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Script("https://astral.sh/uv/install.sh"),
            windows: InstallStep::Winget("astral-sh.uv"),
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::run_capture("uv", &["--version"])
    }
}
