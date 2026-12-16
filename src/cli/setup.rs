use crate::services::setup::SetupService;
use crate::tui::{self, TuiRunError};
use clap::Subcommand;
use std::sync::Arc;

#[derive(Subcommand, Debug)]
pub enum SetupCommands {
    /// 安装前端开发环境
    Frontend,
}

impl SetupCommands {
    pub async fn run(command: SetupCommands) -> Result<(), Box<dyn std::error::Error>> {
        match command {
            SetupCommands::Frontend => run_frontend_setup().await,
        }
    }
}

/// 前端环境安装主流程。
///
/// TTY 终端下进入内嵌 TUI（检测状态实时呈现 + 多选）；非 TTY 或被
/// `--no-tui` 禁用时回退问答模式。安装子进程继承 stdio，无论哪种路径
/// 都在 TUI 退出后的正常终端中执行。
async fn run_frontend_setup() -> Result<(), Box<dyn std::error::Error>> {
    let service = SetupService::frontend();

    // TUI 路径：检测在后台并行执行，状态实时刷新
    if !tui::is_disabled() {
        let input = tui::setup::SetupTuiInput {
            names: service.installer_names_only(),
            detect: Arc::new(|idx| SetupService::frontend().detect_index(idx)),
        };
        match tui::setup::run(input).await {
            Ok(Some(selected)) => {
                install_selected(&service, &selected);
                return Ok(());
            }
            Ok(None) => return Ok(()),          // 用户退出，不安装
            Err(TuiRunError::Unavailable) => {} // 回退问答模式
            Err(TuiRunError::Failed(e)) => return Err(e.into()),
        }
    }

    // 问答降级路径（原流程）
    let items = service.installer_names();

    let selection_items: Vec<String> = items
        .iter()
        .map(|(name, status)| match status {
            Some(ver) => format!("{} [已安装: {}]", name, ver),
            None => name.clone(),
        })
        .collect();

    let selected = dialoguer::MultiSelect::new()
        .with_prompt("选择要安装的前端开发工具")
        .items(&selection_items)
        .interact()?;

    if selected.is_empty() {
        println!("未选择任何组件");
        return Ok(());
    }

    let selected_names: Vec<&str> = selected.iter().map(|&idx| items[idx].0.as_str()).collect();
    println!("\n即将安装: {}", selected_names.join(", "));

    if !dialoguer::Confirm::new()
        .with_prompt("确认安装？")
        .interact()?
    {
        println!("已取消");
        return Ok(());
    }

    install_selected(&service, &selected);
    Ok(())
}

/// 执行安装（子进程继承 stdio，日志直接打印到终端）
fn install_selected(service: &SetupService, selected: &[usize]) {
    let results = service.install_selected(selected);
    let failed = results.iter().filter(|r| r.is_err()).count();
    if failed > 0 {
        eprintln!("{} 个组件安装失败", failed);
    } else {
        println!("所有组件安装完成！");
    }
}
