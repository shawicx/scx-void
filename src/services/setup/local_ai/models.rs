//! Ollama 模型安装:TTY 下交互选择后逐个 `ollama pull`;非交互拉取内置清单。

use std::io::IsTerminal;
use std::path::PathBuf;

use crate::errors::ScxVoidError;
use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

/// 内置推荐模型清单(模型 ID, 说明, 参考大小;均已在 ollama.com 验证存在)
pub const MODEL_MANIFEST: &[(&str, &str, &str)] = &[
    ("qwen3:4b", "通义千问 3(通用对话/推理)", "~2.6 GB"),
    ("llama3.2:3b", "Meta Llama 3.2(轻量通用)", "~2.0 GB"),
    ("deepseek-r1:7b", "DeepSeek R1(推理链)", "~4.7 GB"),
    ("gemma3:4b", "Google Gemma 3(多模态)", "~3.3 GB"),
];

pub struct OllamaModelsInstaller;

impl Installer for OllamaModelsInstaller {
    fn id(&self) -> &'static str {
        "ollama-models"
    }

    fn name(&self) -> &str {
        "Ollama 模型(交互选择)"
    }

    fn group(&self) -> Group {
        Group::LocalAi
    }

    fn depends_on(&self) -> &'static [&'static str] {
        &["ollama"]
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            macos: InstallStep::Custom,
            windows: InstallStep::Custom,
        }
    }

    fn is_installed(&self) -> Option<String> {
        let ollama = resolve_ollama()?;
        let out = detect::run_capture_path(&ollama, &["list"])?;
        let installed: Vec<&str> = out
            .lines()
            .skip(1) // 表头:NAME ID SIZE MODIFIED
            .filter_map(|l| l.split_whitespace().next())
            .collect();
        let missing = MODEL_MANIFEST
            .iter()
            .any(|(id, _, _)| !installed.iter().any(|name| name == id));
        if missing {
            None
        } else {
            Some(format!("{} 个模型已拉取", MODEL_MANIFEST.len()))
        }
    }

    fn install(&self) -> Result<(), ScxVoidError> {
        let ollama = resolve_ollama().ok_or_else(|| ScxVoidError::InstallationFailed {
            component: self.name().to_string(),
            reason: "未找到 ollama,请先安装 Ollama".to_string(),
        })?;
        let models = choose_models()?;
        if models.is_empty() {
            println!("未选择任何模型,跳过");
            return Ok(());
        }
        for model in &models {
            println!("拉取 {} ...", model);
            duct::cmd(&ollama, ["pull", model.as_str()])
                .run()
                .map_err(|e| ScxVoidError::InstallationFailed {
                    component: format!("{} ({})", self.name(), model),
                    reason: e.to_string(),
                })?;
        }
        Ok(())
    }
}

/// 定位 ollama 命令(本运行内新装的不在 PATH 上,查候选目录兜底)
fn resolve_ollama() -> Option<PathBuf> {
    detect::resolve_bin("ollama", &detect::standard_candidate_dirs())
}

/// TTY 下交互选择;`--no-tui` 或非 TTY 时拉取内置清单全部模型
fn choose_models() -> Result<Vec<String>, ScxVoidError> {
    let interactive = !crate::tui::is_disabled() && std::io::stdin().is_terminal();
    if !interactive {
        return Ok(MODEL_MANIFEST
            .iter()
            .map(|(id, _, _)| id.to_string())
            .collect());
    }
    let items: Vec<String> = MODEL_MANIFEST
        .iter()
        .map(|(id, desc, size)| format!("{} [{}] {}", id, size, desc))
        .collect();
    let selected = dialoguer::MultiSelect::new()
        .with_prompt("选择要拉取的 Ollama 模型(空格选中,回车确认)")
        .items(&items)
        .interact()
        .map_err(|e| ScxVoidError::GeneralError(format!("交互失败: {}", e)))?;
    Ok(selected
        .into_iter()
        .map(|i| MODEL_MANIFEST[i].0.to_string())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_ids_are_unique_and_non_empty() {
        let mut ids: Vec<&str> = MODEL_MANIFEST.iter().map(|(id, _, _)| *id).collect();
        ids.sort_unstable();
        let n = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), n);
        assert!(ids.iter().all(|id| id.contains(':')));
    }
}
