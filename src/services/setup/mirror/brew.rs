//! Homebrew 镜像(经 chsrc 换源,仅 macOS)。

use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct BrewMirrorInstaller;

impl Installer for BrewMirrorInstaller {
    fn id(&self) -> &'static str {
        "mirror-brew"
    }

    fn name(&self) -> &str {
        "Homebrew 镜像"
    }

    fn group(&self) -> Group {
        Group::Mirror
    }

    fn depends_on(&self) -> &'static [&'static str] {
        &["chsrc"]
    }

    fn steps(&self) -> InstallSteps {
        let step = InstallStep::Bin {
            bin: "chsrc",
            args: &["set", "brew"],
        };
        InstallSteps {
            macos: step,
            windows: step,
        }
    }

    fn is_installed(&self) -> Option<String> {
        if let Ok(v) = std::env::var("HOMEBREW_BOTTLE_DOMAIN") {
            return Some(v);
        }
        let rc = detect::shell_rc_path()?;
        detect::file_contains(&rc, "HOMEBREW_BOTTLE_DOMAIN").then(|| "已配置".to_string())
    }
}
