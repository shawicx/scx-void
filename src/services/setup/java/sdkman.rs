use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct SdkmanInstaller;

impl Installer for SdkmanInstaller {
    fn id(&self) -> &'static str {
        "sdkman"
    }

    fn name(&self) -> &str {
        "SDKMAN!"
    }

    fn group(&self) -> Group {
        Group::Java
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Script("https://get.sdkman.io"),
            // Windows 仅支持 WSL / Git Bash,引导官方文档
            windows: InstallStep::Manual {
                url: "https://sdkman.io/install",
            },
        }
    }

    fn is_installed(&self) -> Option<String> {
        if let Some(v) = detect::run_capture("sdk", &["version"]) {
            return Some(v);
        }
        let home = detect::home_dir()?;
        let init = home.join(".sdkman").join("bin").join("sdkman-init.sh");
        init.is_file().then(|| "已安装".to_string())
    }
}
