use std::path::Path;

use crate::errors::ScxVoidError;
use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct OllamaInstaller;

impl Installer for OllamaInstaller {
    fn id(&self) -> &'static str {
        "ollama"
    }

    fn name(&self) -> &str {
        "Ollama"
    }

    fn group(&self) -> Group {
        Group::LocalAi
    }

    fn recommended(&self) -> bool {
        true
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Custom,
            windows: InstallStep::Winget("Ollama.Ollama"),
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::run_capture("ollama", &["--version"])
            .or_else(|| detect::macos_app_version("Ollama"))
            .or_else(|| {
                // 官方脚本安装位置(/usr/local/bin/ollama)
                Path::new("/usr/local/bin/ollama")
                    .is_file()
                    .then(|| "已安装".to_string())
            })
    }

    fn install(&self) -> Result<(), ScxVoidError> {
        #[cfg(target_os = "macos")]
        {
            let failed = |reason: String| ScxVoidError::InstallationFailed {
                component: self.name().to_string(),
                reason,
            };
            let brew = detect::resolve_brew()
                .ok_or_else(|| failed("未找到 Homebrew,请先安装 Homebrew".to_string()))?;
            duct::cmd(&brew, ["install", "ollama"])
                .run()
                .map_err(|e| failed(e.to_string()))?;
            // 常驻服务(brew services 定义了 keep-alive)
            duct::cmd(&brew, ["services", "start", "ollama"])
                .run()
                .map(|_| ())
                .map_err(|e| failed(format!("启动 ollama 服务失败: {}", e)))
        }
        #[cfg(target_os = "windows")]
        {
            self.steps().current().run(self.name())
        }
    }
}
