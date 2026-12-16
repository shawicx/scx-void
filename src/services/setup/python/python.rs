use std::path::PathBuf;

use crate::errors::ScxVoidError;
use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct PythonInstaller;

impl Installer for PythonInstaller {
    fn id(&self) -> &'static str {
        "python"
    }

    fn name(&self) -> &str {
        "Python (uv 管理)"
    }

    fn group(&self) -> Group {
        Group::Python
    }

    fn recommended(&self) -> bool {
        true
    }

    fn depends_on(&self) -> &'static [&'static str] {
        &["uv"]
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Custom,
            windows: InstallStep::Custom,
        }
    }

    fn is_installed(&self) -> Option<String> {
        if let Some(v) = detect::run_capture(python_bin(), &["--version"]) {
            return Some(v);
        }
        // 系统解释器缺失时,uv 管理的解释器也算已安装
        let uv = resolve_uv()?;
        let out = detect::run_capture_path(&uv, &["python", "list", "--only-installed"])?;
        let first = out.lines().next()?.trim().to_string();
        if first.is_empty() {
            None
        } else {
            Some(first)
        }
    }

    fn install(&self) -> Result<(), ScxVoidError> {
        let uv = resolve_uv().ok_or_else(|| ScxVoidError::InstallationFailed {
            component: self.name().to_string(),
            reason: "未找到 uv,请先安装 uv".to_string(),
        })?;
        duct::cmd(&uv, ["python", "install"])
            .run()
            .map(|_| ())
            .map_err(|e| ScxVoidError::InstallationFailed {
                component: self.name().to_string(),
                reason: e.to_string(),
            })
    }
}

fn python_bin() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "python"
    }
    #[cfg(not(target_os = "windows"))]
    {
        "python3"
    }
}

/// 定位 uv(本运行内新装的 uv 不在 PATH 上,需查候选目录)
fn resolve_uv() -> Option<PathBuf> {
    detect::resolve_bin("uv", &detect::standard_candidate_dirs())
}
