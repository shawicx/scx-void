use crate::errors::ScxVoidError;
use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct RustToolchainInstaller;

impl Installer for RustToolchainInstaller {
    fn id(&self) -> &'static str {
        "rust"
    }

    fn name(&self) -> &str {
        "Rust (stable)"
    }

    fn group(&self) -> Group {
        Group::Rust
    }

    fn recommended(&self) -> bool {
        true
    }

    fn depends_on(&self) -> &'static [&'static str] {
        &["rustup"]
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Custom,
            windows: InstallStep::Custom,
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::run_capture("rustc", &["--version"]).and_then(parse_rustc_version)
    }

    fn install(&self) -> Result<(), ScxVoidError> {
        // rustup 可能在 ~/.cargo/bin 而非 PATH(本运行内新装)
        let extra: Vec<std::path::PathBuf> = detect::cargo_bin_dir().into_iter().collect();
        let rustup = detect::resolve_bin("rustup", &extra).ok_or_else(|| {
            ScxVoidError::InstallationFailed {
                component: self.name().to_string(),
                reason: "未找到 rustup,请先安装 Rustup".to_string(),
            }
        })?;

        duct::cmd(&rustup, ["toolchain", "install", "stable"])
            .run()
            .map_err(|e| ScxVoidError::InstallationFailed {
                component: self.name().to_string(),
                reason: e.to_string(),
            })?;

        duct::cmd(&rustup, ["default", "stable"])
            .run()
            .map(|_| ())
            .map_err(|e| ScxVoidError::InstallationFailed {
                component: self.name().to_string(),
                reason: format!("设置默认工具链失败: {}", e),
            })
    }
}

/// 从 `rustc --version`(形如 `rustc 1.90.0 (hash date)`)解析版本
fn parse_rustc_version(output: String) -> Option<String> {
    output
        .lines()
        .next()
        .and_then(|l| l.strip_prefix("rustc "))
        .and_then(|rest| rest.split_whitespace().next())
        .map(|v| v.to_string())
        .filter(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rustc_output() {
        let out = "rustc 1.90.0 (1234abcd 2025-09-18)".to_string();
        assert_eq!(parse_rustc_version(out).as_deref(), Some("1.90.0"));
    }

    #[test]
    fn returns_none_for_unexpected_output() {
        assert_eq!(parse_rustc_version("not found".to_string()), None);
    }
}
