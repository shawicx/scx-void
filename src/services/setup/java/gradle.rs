use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct GradleInstaller;

impl Installer for GradleInstaller {
    fn id(&self) -> &'static str {
        "gradle"
    }

    fn name(&self) -> &str {
        "Gradle"
    }

    fn group(&self) -> Group {
        Group::Java
    }

    fn depends_on(&self) -> &'static [&'static str] {
        &["jdk"]
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Brew {
                cask: false,
                name: "gradle",
            },
            // winget 无 Gradle 包,只能引导官网下载
            windows: InstallStep::Manual {
                url: "https://gradle.org/install/",
            },
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::run_capture("gradle", &["--version"]).and_then(|v| {
            v.lines()
                .find_map(|l| l.strip_prefix("Gradle ").map(|ver| ver.trim().to_string()))
                .filter(|s| !s.is_empty())
        })
    }
}
