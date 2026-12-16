//! Maven / Gradle 镜像(chsrc 同一配方,写 ~/.m2/settings.xml)。

use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct JavaMirrorInstaller;

impl Installer for JavaMirrorInstaller {
    fn id(&self) -> &'static str {
        "mirror-java"
    }

    fn name(&self) -> &str {
        "Maven / Gradle 镜像"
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
            args: &["set", "java"],
        };
        InstallSteps {
            macos: step,
            windows: step,
        }
    }

    fn is_installed(&self) -> Option<String> {
        let settings = detect::home_dir()?.join(".m2").join("settings.xml");
        detect::file_contains(&settings, "<mirror>").then(|| "已配置".to_string())
    }
}
