use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct RustupInstaller;

impl Installer for RustupInstaller {
    fn id(&self) -> &'static str {
        "rustup"
    }

    fn name(&self) -> &str {
        "Rustup"
    }

    fn group(&self) -> Group {
        Group::Rust
    }

    fn recommended(&self) -> bool {
        true
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            // 官方脚本装到 ~/.cargo、~/.rustup 并自动写 rc
            macos: InstallStep::Script("https://sh.rustup.rs"),
            windows: InstallStep::Winget("Rustlang.Rustup"),
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::run_capture("rustup", &["--version"]).or_else(|| {
            // 本运行内新装的 rustup 不在 PATH 上,查 ~/.cargo/bin 兜底
            detect::cargo_bin_dir()
                .and_then(|dir| detect::resolve_bin("rustup", &[dir]))
                .map(|_| "已安装".to_string())
        })
    }
}
