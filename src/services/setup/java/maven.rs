use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct MavenInstaller;

impl Installer for MavenInstaller {
    fn id(&self) -> &'static str {
        "maven"
    }

    fn name(&self) -> &str {
        "Maven"
    }

    fn group(&self) -> Group {
        Group::Java
    }

    fn recommended(&self) -> bool {
        true
    }

    fn depends_on(&self) -> &'static [&'static str] {
        &["jdk"]
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Brew {
                cask: false,
                name: "maven",
            },
            // winget 无 Maven 包,只能引导官网下载
            windows: InstallStep::Manual {
                url: "https://maven.apache.org/download.cgi",
            },
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::run_capture("mvn", &["-version"])
            .and_then(|v| v.lines().next().map(|l| l.trim().to_string()))
            .filter(|s| !s.is_empty())
    }
}
