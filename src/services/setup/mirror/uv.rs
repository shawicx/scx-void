//! uv 镜像(经 chsrc 换源)。

use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct UvMirrorInstaller;

impl Installer for UvMirrorInstaller {
    fn id(&self) -> &'static str {
        "mirror-uv"
    }

    fn name(&self) -> &str {
        "uv 镜像"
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
            args: &["set", "uv"],
        };
        InstallSteps {
            macos: step,
            windows: step,
        }
    }

    fn is_installed(&self) -> Option<String> {
        // chsrc set uv 写入 ~/.config/uv/uv.toml 的 [[index]] 配置
        let config = detect::home_dir()?
            .join(".config")
            .join("uv")
            .join("uv.toml");
        detect::file_contains(&config, "[[index]]").then(|| "已配置".to_string())
    }
}
