use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct CodexInstaller;

impl Installer for CodexInstaller {
    fn id(&self) -> &'static str {
        "codex"
    }

    fn name(&self) -> &str {
        "Codex CLI"
    }

    fn group(&self) -> Group {
        Group::AiIde
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Brew {
                cask: true,
                name: "codex",
            },
            windows: InstallStep::Winget("OpenAI.Codex"),
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::run_capture("codex", &["--version"])
    }
}
