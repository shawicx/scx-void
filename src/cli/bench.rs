use dialoguer::{Confirm, MultiSelect};
use std::io::{self, Write};

use crate::errors::ScxVoidError;
use crate::services::bench::config;
use crate::services::bench::ollama::OllamaClient;
use crate::services::bench::questions::{CATEGORIES, JudgeResult, builtin_questions};
use crate::services::bench::report;
use crate::services::bench::runner::{QuestionProgress, run_bench};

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

/// 交互式基准测试主流程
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

    // ③ 列出模型，交互多选
    let models = client.list_models().await?;
    if models.is_empty() {
        println!("本地没有已安装的模型，请先执行: ollama pull <模型名>");
        return Ok(());
    }

    println!();
    let model_names: Vec<String> = models.iter().map(|m| m.name.clone()).collect();
    let model_labels: Vec<String> = models
        .iter()
        .map(|m| {
            let size = format_size(m.size);
            match (&m.details.family, &m.details.parameter_size) {
                (Some(fam), Some(ps)) => format!("{} ({}, {})", m.name, fam, ps),
                _ => format!("{} ({})", m.name, size),
            }
        })
        .collect();

    let selected = MultiSelect::new()
        .with_prompt("选择要测试的模型（空格选中，回车确认）")
        .items(&model_labels)
        .interact()
        .map_err(|e| ScxVoidError::GeneralError(format!("交互失败: {}", e)))?;

    if selected.is_empty() {
        println!("未选择模型，退出");
        return Ok(());
    }
    let selected_models: Vec<String> = selected.iter().map(|i| model_names[*i].clone()).collect();
    println!();

    // ④ 选择题库：内置类别 + 自定义题目
    let builtin = builtin_questions();
    let custom_qs: Vec<_> = cfg
        .questions
        .iter()
        .map(config::custom_to_question)
        .collect();

    let mut categories: Vec<(String, String, usize)> = Vec::new(); // (key, label, count)
    for cat in CATEGORIES {
        let count = builtin.iter().filter(|q| q.category == cat.key).count();
        categories.push((cat.key.to_string(), cat.label.to_string(), count));
    }
    if !custom_qs.is_empty() {
        categories.push(("custom".to_string(), "自定义题目".to_string(), custom_qs.len()));
    }

    let cat_labels: Vec<String> = categories
        .iter()
        .map(|(key, label, count)| format!("{} [{}] {} 题", label, key, count))
        .collect();

    // 默认勾选配置文件指定的类别
    let defaults: Vec<bool> = categories
        .iter()
        .map(|(key, _, _)| cfg.default_categories.iter().any(|c| c == key))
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

    // ⑤ 组装题目
    let mut questions = Vec::new();
    for &i in &selected_cats {
        let (key, _, _) = &categories[i];
        if key == "custom" {
            questions.extend(custom_qs.iter().cloned());
        } else {
            questions.extend(
                builtin
                    .iter()
                    .filter(|q| &q.category == key)
                    .cloned(),
            );
        }
    }
    println!("\n共 {} 道题，对 {} 个模型开始测试...", questions.len(), selected_models.len());
    println!();

    // ⑥ 执行
    let results = run_bench(&cfg, &client, &selected_models, &questions, None, |progress| {
        print_progress(&progress);
    })
    .await?;

    // ⑦ 输出终端报告
    print!("\n{}", report::render_terminal_table(&results));
    io::stdout().flush().ok();

    // ⑧ 询问是否保存报告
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

/// 打印单题进度
fn print_progress(progress: &QuestionProgress) {
    match progress {
        QuestionProgress::Started {
            model,
            index,
            total,
            question,
        } => {
            print!(
                "[{}/{}] {} #{} ",
                index + 1,
                total,
                model,
                question.name
            );
            io::stdout().flush().ok();
        }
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

/// 字节数格式化
fn format_size(bytes: u64) -> String {
    const GB: u64 = 1024 * 1024 * 1024;
    const MB: u64 = 1024 * 1024;
    if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.0} MB", bytes as f64 / MB as f64)
    } else {
        format!("{} B", bytes)
    }
}