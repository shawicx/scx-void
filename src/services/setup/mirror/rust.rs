//! Cargo / Rustup 镜像(经 chsrc 换源)。

use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct CargoMirrorInstaller;

impl Installer for CargoMirrorInstaller {
    fn id(&self) -> &'static str {
        "mirror-rust"
    }

    fn name(&self) -> &str {
        "Cargo 镜像"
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
            args: &["set", "rust"],
        };
        InstallSteps {
            macos: step,
            windows: step,
        }
    }

    fn is_installed(&self) -> Option<String> {
        // chsrc set rust 写入 ~/.cargo/config.toml 的 source 替换配置
        let config = detect::home_dir()?.join(".cargo").join("config.toml");
        let mirrored = detect::file_contains(&config, "replace-with")
            || detect::file_contains(&config, "source.crates-io");
        mirrored.then(|| "已配置".to_string())
    }
}

pub struct RustupMirrorInstaller;

impl Installer for RustupMirrorInstaller {
    fn id(&self) -> &'static str {
        "mirror-rustup"
    }

    fn name(&self) -> &str {
        "Rustup 镜像"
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
            args: &["set", "rustup"],
        };
        InstallSteps {
            macos: step,
            windows: step,
        }
    }

    fn is_installed(&self) -> Option<String> {
        // chsrc set rustup 导出 RUSTUP_DIST_SERVER / RUSTUP_UPDATE_ROOT
        if let Ok(v) = std::env::var("RUSTUP_DIST_SERVER") {
            return Some(v);
        }
        let rc = detect::shell_rc_path()?;
        detect::file_contains(&rc, "RUSTUP_DIST_SERVER").then(|| "已配置".to_string())
    }
}
