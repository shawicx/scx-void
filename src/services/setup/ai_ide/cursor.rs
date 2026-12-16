use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct CursorInstaller;

impl Installer for CursorInstaller {
    fn id(&self) -> &'static str {
        "cursor"
    }

    fn name(&self) -> &str {
        "Cursor"
    }

    fn group(&self) -> Group {
        Group::AiIde
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            // Homebrew 已无 cursor cask,官方也未提供脚本安装,只能引导官网下载
            macos: InstallStep::Manual {
                url: "https://cursor.com/download",
            },
            windows: InstallStep::Winget("Anysphere.Cursor"),
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::run_capture("cursor", &["--version"])
            .or_else(|| detect::macos_app_version("Cursor"))
    }
}
