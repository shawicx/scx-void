use dialoguer::{Confirm, MultiSelect};
use std::io::{self, Write};

use tokio_util::sync::CancellationToken;

use crate::errors::ScxVoidError;
use crate::services::bench::config;
use crate::services::bench::ollama::OllamaClient;
use crate::services::bench::questions::JudgeResult;
use crate::services::bench::report;
use crate::services::bench::runner::{run_bench, QuestionProgress};
use crate::tui::{self, TuiRunError};

/// bench 命令子命令
#[derive(Debug)]
pub enum BenchCommand {
    /// 交互式运行基准测试
    Run,
    /// 查看/初始化全局配置文件
    Config,
}

/// 执行 bench 命令
pub async fn run_bench_command(command: BenchCommand) -> Result<(), ScxVoidError> {
    match command {
        BenchCommand::Run => run_interactive().await,
        BenchCommand::Config => show_or_init_config(),
    }
}

/// 交互式基准测试主流程。
///
/// TTY 终端下进入内嵌 TUI（选模型 → 选题库 → 运行 → 报告）；
/// 非 TTY 或被 `--no-tui` 禁用时回退到问答模式（原 dialoguer 流程）。
async fn run_interactive() -> Result<(), ScxVoidError> {
    // ① 加载配置
    let cfg = config::load_config()?;
    println!("已加载配置: {}", config::config_path().display());
    println!("Ollama 地址: {}", cfg.host);
    println!();

    // ② 连接检查
    let client = OllamaClient::new(&cfg.host);
    print!("检查 Ollama 服务... ");
    io::stdout().flush().ok();
    client.ping().await?;
    println!("连接成功");

    // ③ 列出模型
    let models = client.list_models().await?;
    if models.is_empty() {
        println!("本地没有已安装的模型，请先执行: ollama pull <模型名>");
        return Ok(());
    }
    println!();

    // 模型与题库条目：TUI 与问答模式共用同一份数据
    let entries = tui::bench::model_entries(&models);
    let categories = tui::bench::category_entries(&cfg);

    // TUI 路径：终端可用且未被 --no-tui 禁用时进入
    if !tui::is_disabled() {
        let input = tui::bench::BenchTuiInput {
            host: cfg.host.clone(),
            models: entries.clone(),
            categories: categories.clone(),
            default_categories: cfg.default_categories.clone(),
        };
        match tui::bench::run(input, cfg.clone(), client.clone()).await {
            Ok(()) => return Ok(()),
            // 非 TTY / 初始化失败：回退问答模式
            Err(TuiRunError::Unavailable) => {}
            Err(TuiRunError::Failed(e)) => {
                return Err(ScxVoidError::GeneralError(format!("TUI 界面错误: {}", e)));
            }
        }
    }

    // ④ 问答模式：选择模型
    let model_labels: Vec<String> = entries.iter().map(|m| m.label.clone()).collect();
    let selected = MultiSelect::new()
        .with_prompt("选择要测试的模型（空格选中，回车确认）")
        .items(&model_labels)
        .interact()
        .map_err(|e| ScxVoidError::GeneralError(format!("交互失败: {}", e)))?;

    if selected.is_empty() {
        println!("未选择模型，退出");
        return Ok(());
    }
    let selected_models: Vec<String> = selected.iter().map(|&i| entries[i].name.clone()).collect();
    println!();

    // ⑤ 问答模式：选择题库
    let cat_labels: Vec<String> = categories
        .iter()
        .map(|c| format!("{} [{}] {} 题", c.label, c.key, c.questions.len()))
        .collect();
    let defaults: Vec<bool> = categories
        .iter()
        .map(|c| cfg.default_categories.iter().any(|d| d == &c.key))
        .collect();

    let selected_cats = MultiSelect::new()
        .with_prompt("选择题库（默认已勾选配置中的类别）")
        .items(&cat_labels)
        .defaults(&defaults)
        .interact()
        .map_err(|e| ScxVoidError::GeneralError(format!("交互失败: {}", e)))?;

    if selected_cats.is_empty() {
        println!("未选择题库，退出");
        return Ok(());
    }

    // ⑥ 组装题目
    let mut questions = Vec::new();
    for &i in &selected_cats {
        questions.extend(categories[i].questions.iter().cloned());
    }
    println!(
        "\n共 {} 道题，对 {} 个模型开始测试...",
        questions.len(),
        selected_models.len()
    );
    println!();

    // ⑦ 执行（协作取消：Ctrl+C 触发取消并保留已完成题目，再次 Ctrl+C 直接退出）
    let cancel = CancellationToken::new();
    install_ctrl_c_watcher(cancel.clone());
    let results = run_bench(
        &cfg,
        &client,
        &selected_models,
        &questions,
        None,
        &cancel,
        |progress| {
            print_progress(&progress);
        },
    )
    .await?;

    // ⑧ 输出终端报告
    print!("\n{}", report::render_terminal_table(&results));
    io::stdout().flush().ok();

    // ⑨ 询问是否保存报告
    if Confirm::new()
        .with_prompt("是否保存报告到 ~/.scx-void/bench-reports/？")
        .default(true)
        .interact()
        .map_err(|e| ScxVoidError::GeneralError(format!("交互失败: {}", e)))?
    {
        match report::save_markdown_report(&results) {
            Ok(path) => println!("报告已保存: {}", path.display()),
            Err(e) => eprintln!("保存报告失败: {}", e),
        }
    }

    Ok(())
}

/// 问答模式下把 Ctrl+C 转为协作取消信号。
///
/// 原实现由 run_bench 内部监听 Ctrl+C；改为传入取消令牌后由本层转换，
/// 第二次 Ctrl+C 直接退出进程作为兜底。
fn install_ctrl_c_watcher(cancel: CancellationToken) {
    tokio::spawn(async move {
        let mut first = true;
        while tokio::signal::ctrl_c().await.is_ok() {
            if first {
                first = false;
                cancel.cancel();
            } else {
                std::process::exit(130);
            }
        }
    });
}

/// 打印单题进度
fn print_progress(progress: &QuestionProgress) {
    match progress {
        QuestionProgress::Started {
            model,
            index,
            total,
            question,
        } => {
            print!("[{}/{}] {} #{} ", index + 1, total, model, question.name);
            io::stdout().flush().ok();
        }
        // 问答模式保持逐行输出，忽略流式片段
        QuestionProgress::Chunk { .. } => {}
        QuestionProgress::Finished {
            result,
            elapsed_secs,
            ..
        } => {
            let mark = match result {
                JudgeResult::Pass => "\x1b[32m✔\x1b[0m",
                JudgeResult::Fail => "\x1b[31m✘\x1b[0m",
                JudgeResult::Unknown(_) => "\x1b[33m?\x1b[0m",
            };
            println!("{} {:.1}s", mark, elapsed_secs);
        }
        QuestionProgress::Failed { reason, .. } => {
            println!("\x1b[31m✘ 失败\x1b[0m ({})", reason);
        }
    }
}

/// 查看或初始化全局配置文件
fn show_or_init_config() -> Result<(), ScxVoidError> {
    let path = config::config_path();
    if path.exists() {
        let text = std::fs::read_to_string(&path)
            .map_err(|e| ScxVoidError::FileSystemError(format!("读取配置失败: {}", e)))?;
        println!("配置文件: {}", path.display());
        println!("----------------------------------------");
        println!("{}", text);
        println!("----------------------------------------");
        println!("提示: 修改后重新运行 scx-void bench 生效");
    } else {
        std::fs::create_dir_all(path.parent().unwrap())
            .map_err(|e| ScxVoidError::FileSystemError(format!("创建目录失败: {}", e)))?;
        std::fs::write(&path, config::default_config_toml())
            .map_err(|e| ScxVoidError::FileSystemError(format!("写入配置失败: {}", e)))?;
        println!("已生成默认配置文件: {}", path.display());
        println!("可在其中添加 [[question]] 自定义题目");
    }
    Ok(())
}
