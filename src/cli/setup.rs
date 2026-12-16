use crate::errors::ScxVoidError;
use crate::services::setup::{InstallReport, SetupService};
use crate::tui::{self, TuiRunError};
use clap::Subcommand;
use dialoguer::{Confirm, MultiSelect};
use std::sync::Arc;

#[derive(Subcommand, Debug)]
pub enum SetupCommands {
    /// 搭建开发环境(按分组选择并安装)
    Devenv,
}

impl SetupCommands {
    pub async fn run(command: SetupCommands) -> Result<(), Box<dyn std::error::Error>> {
        match command {
            SetupCommands::Devenv => run_devenv_setup().await,
        }
    }
}

/// 开发环境安装主流程。
///
/// TTY 终端下进入两级内嵌 TUI(选分组 → 选组件,检测状态实时呈现);
/// 非 TTY 或被 `--no-tui` 禁用时回退问答模式。选择完成后回终端打印
/// 安装计划(含自动补全的依赖),确认后执行——安装子进程继承 stdio,
/// 无论哪种路径都在 TUI 退出后的正常终端中进行。
async fn run_devenv_setup() -> Result<(), Box<dyn std::error::Error>> {
    let service = Arc::new(SetupService::new());

    // TUI 路径:检测在后台并行执行,状态实时刷新
    if !tui::is_disabled() {
        let components = service.components();
        let groups = service.groups();
        let input = tui::setup::SetupTuiInput {
            names: service.installer_names_only(),
            groups: groups
                .iter()
                .map(|(group, range)| tui::setup::GroupEntry {
                    title: group.title().to_string(),
                    range: range.clone(),
                })
                .collect(),
            group_titles: components
                .iter()
                .map(|c| c.group_title.to_string())
                .collect(),
            deps: components.iter().map(|c| c.dep_names.clone()).collect(),
            manual: components.iter().map(|c| c.manual).collect(),
            recommended: components.iter().map(|c| c.recommended).collect(),
            detect: {
                let svc = Arc::clone(&service);
                Arc::new(move |idx| svc.detect_index(idx))
            },
        };
        match tui::setup::run(input).await {
            Ok(Some(selected)) => return confirm_and_install(&service, &selected),
            Ok(None) => return Ok(()),          // 用户退出,不安装
            Err(TuiRunError::Unavailable) => {} // 回退问答模式
            Err(TuiRunError::Failed(e)) => return Err(e.into()),
        }
    }

    // 问答降级路径(检测并行执行,避免 40 个子进程串行等待)
    let components = service.components();
    let versions = detect_all_parallel(Arc::clone(&service));

    let selection_items: Vec<String> = components
        .iter()
        .enumerate()
        .map(|(idx, c)| match &versions[idx] {
            Some(v) => format!("[{}] {} [已安装: {}]", c.group_title, c.name, v),
            None if c.manual => format!("[{}] {} [未安装(需手动)]", c.group_title, c.name),
            None => format!("[{}] {}", c.group_title, c.name),
        })
        .collect();

    let selected = MultiSelect::new()
        .with_prompt("选择要安装的开发环境组件")
        .items(&selection_items)
        .interact()?;

    if selected.is_empty() {
        println!("未选择任何组件");
        return Ok(());
    }

    confirm_and_install(&service, &selected)
}

/// 并行检测全部组件(每个组件一个线程,与 TUI 行为一致)
fn detect_all_parallel(service: Arc<SetupService>) -> Vec<Option<String>> {
    let total = service.len();
    let (tx, rx) = std::sync::mpsc::channel::<(usize, Option<String>)>();
    for idx in 0..total {
        let service = Arc::clone(&service);
        let tx = tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send((idx, service.detect_index(idx)));
        });
    }
    drop(tx);
    let mut versions: Vec<Option<String>> = vec![None; total];
    for (idx, version) in rx {
        versions[idx] = version;
    }
    versions
}

/// 打印安装计划 → 确认 → 执行 → 摘要
fn confirm_and_install(
    service: &SetupService,
    selected: &[usize],
) -> Result<(), Box<dyn std::error::Error>> {
    let plan = service.plan(selected)?;
    println!("\n{}", service.render_plan_text(&plan));

    if !Confirm::new()
        .with_prompt("确认安装?")
        .default(true)
        .interact()?
    {
        println!("已取消");
        return Ok(());
    }

    let report = service.install_plan(&plan);
    print_summary(&report);

    if report.failed.is_empty() {
        Ok(())
    } else {
        Err(Box::new(ScxVoidError::GeneralError(format!(
            "{} 个组件安装失败",
            report.failed.len()
        ))))
    }
}

/// 打印安装摘要与后续步骤
fn print_summary(report: &InstallReport) {
    println!();
    if !report.installed.is_empty() {
        println!(
            "✓ 已安装 {} 个:{}",
            report.installed.len(),
            report.installed.join(", ")
        );
    }
    if !report.skipped.is_empty() {
        println!(
            "  检测到已安装跳过 {} 个:{}",
            report.skipped.len(),
            report.skipped.join(", ")
        );
    }
    for (name, url) in &report.manual {
        println!("→ {} 需手动安装: {}", name, url);
    }
    for (name, dep) in &report.skipped_by_failure {
        println!("! {} 已跳过(依赖的 {} 未安装成功)", name, dep);
    }
    for (name, reason) in &report.failed {
        println!("✗ {} 安装失败: {}", name, reason);
    }
    println!();
    println!("提示:重开终端使 PATH 与环境变量生效;");
    println!("      安装了 Ollama 模型后可运行 scx-void bench 做本地基准测试。");
}
