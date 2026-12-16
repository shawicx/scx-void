use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct ClaudeCodeInstaller;

impl Installer for ClaudeCodeInstaller {
    fn id(&self) -> &'static str {
        "claude-code"
    }

    fn name(&self) -> &str {
        "Claude Code"
    }

    fn group(&self) -> Group {
        Group::AiIde
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Brew {
                cask: true,
                name: "claude-code",
            },
            windows: InstallStep::Winget("Anthropic.ClaudeCode"),
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::run_capture("claude", &["--version"])
    }
}
