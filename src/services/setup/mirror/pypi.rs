//! PyPI 镜像(经 chsrc 换源)。

use std::path::PathBuf;

use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct PyPiMirrorInstaller;

impl Installer for PyPiMirrorInstaller {
    fn id(&self) -> &'static str {
        "mirror-python"
    }

    fn name(&self) -> &str {
        "PyPI 镜像"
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
            args: &["set", "python"],
        };
        InstallSteps {
            macos: step,
            windows: step,
        }
    }

    fn is_installed(&self) -> Option<String> {
        pip_config_contains("index-url").then(|| "已配置".to_string())
    }
}

/// pip 配置文件(macOS/Linux: ~/.config/pip/pip.conf 与 ~/.pip/pip.conf;Windows: %APPDATA%\pip\pip.ini)
fn pip_config_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(home) = detect::home_dir() {
        paths.push(home.join(".config").join("pip").join("pip.conf"));
        paths.push(home.join(".pip").join("pip.conf"));
    }
    #[cfg(target_os = "windows")]
    if let Some(appdata) = std::env::var_os("APPDATA") {
        paths.push(PathBuf::from(appdata).join("pip").join("pip.ini"));
    }
    paths
}

fn pip_config_contains(needle: &str) -> bool {
    pip_config_paths()
        .iter()
        .any(|path| detect::file_contains(path, needle))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pip_config_detects_needle() {
        let dir = tempfile::tempdir().unwrap();
        let conf = dir.path().join("pip.conf");
        std::fs::write(
            &conf,
            "[global]\nindex-url = https://mirrors.example.com/pypi/simple\n",
        )
        .unwrap();
        assert!(detect::file_contains(&conf, "index-url"));
        assert!(!detect::file_contains(
            &dir.path().join("nope.conf"),
            "index-url"
        ));
    }
}
