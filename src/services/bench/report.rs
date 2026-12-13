use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

use crate::errors::ScxVoidError;
use crate::services::bench::questions::JudgeResult;
use crate::services::bench::runner::ModelResult;

/// 报告格式
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ReportFormat {
    /// Markdown 文件
    Markdown,
}

/// 生成 Markdown 报告并写入 ~/.scx-void/bench-reports/时间戳.md
pub fn save_markdown_report(results: &[ModelResult]) -> Result<PathBuf, ScxVoidError> {
    let dir = report_dir()?;
    let timestamp = timestamp_str();
    let path = dir.join(format!("bench-{}.md", timestamp));

    let content = render_markdown(results);
    fs::write(&path, content)
        .map_err(|e| ScxVoidError::FileSystemError(format!("写入报告失败: {}", e)))?;
    Ok(path)
}

fn report_dir() -> Result<PathBuf, ScxVoidError> {
    let dir = dirs::home_dir()
        .ok_or_else(|| ScxVoidError::FileSystemError("无法获取用户主目录".to_string()))?
        .join(".scx-void")
        .join("bench-reports");
    fs::create_dir_all(&dir)
        .map_err(|e| ScxVoidError::FileSystemError(format!("创建报告目录失败: {}", e)))?;
    Ok(dir)
}

fn timestamp_str() -> String {
    let duration = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = duration.as_secs();
    // 简化时间戳：YYYYMMDD-HHMMSS（UTC）
    let dt = chrono_lite(secs);
    format!("{:04}{:02}{:02}-{:02}{:02}{:02}", dt.0, dt.1, dt.2, dt.3, dt.4, dt.5)
}

/// 极简 UTC 时间计算（避免引入 chrono 依赖）
fn chrono_lite(epoch_secs: u64) -> (u64, u64, u64, u64, u64, u64) {
    let days = epoch_secs / 86400;
    let secs_of_day = epoch_secs % 86400;
    let h = secs_of_day / 3600;
    let m = (secs_of_day % 3600) / 60;
    let s = secs_of_day % 60;

    // 从 1970-01-01 推算年月日（格里高利历）
    let mut y = 1970i64;
    let mut d = days as i64;
    loop {
        let days_in_year = if is_leap(y) { 366 } else { 365 };
        if d < days_in_year {
            break;
        }
        d -= days_in_year;
        y += 1;
    }
    let month_days = [31, if is_leap(y) { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut mo = 0usize;
    for (i, &md) in month_days.iter().enumerate() {
        if d < md as i64 {
            mo = i;
            break;
        }
        d -= md as i64;
    }

    (y as u64, mo as u64 + 1, (d + 1) as u64, h, m, s)
}

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

/// 渲染 Markdown 报告
pub fn render_markdown(results: &[ModelResult]) -> String {
    let mut out = String::new();
    out.push_str("# Ollama 模型基准测试报告\n\n");
    out.push_str(&format!("- 生成时间: {}\n", timestamp_str()));
    out.push_str(&format!("- 测试模型: {} 个\n\n", results.len()));

    // 总览对比表
    out.push_str("## 模型对比\n\n");
    out.push_str("| 模型 | 总分 | 平均延迟 | 平均速度 (tok/s) |\n");
    out.push_str("|---|---|---|---|\n");
    for r in results {
        out.push_str(&format!(
            "| {} | {}/{} | {} | {} |\n",
            r.model,
            r.score(),
            r.total(),
            fmt_latency(r.avg_latency()),
            fmt_tps(r.avg_tps()),
        ));
    }
    out.push('\n');

    // 每个模型明细
    for r in results {
        out.push_str(&format!("## {} 明细\n\n", r.model));

        // 分类得分
        out.push_str("### 分类得分\n\n");
        out.push_str("| 分类 | 得分 |\n|---|---|\n");
        for (cat, correct, total) in r.category_scores() {
            out.push_str(&format!("| {} | {}/{} |\n", cat, correct, total));
        }
        out.push('\n');

        // 逐题结果
        out.push_str("### 逐题结果\n\n");
        out.push_str("| # | 分类 | 题目 | 结果 | 耗时 | 速度 |\n");
        out.push_str("|---|---|---|---|---|---|\n");
        for (i, o) in r.outcomes.iter().enumerate() {
            let mark = match &o.result {
                JudgeResult::Pass => "✔",
                JudgeResult::Fail => "✘",
                JudgeResult::Unknown(_) => "?",
            };
            out.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} |\n",
                i + 1,
                o.question.category,
                escape_md(&o.question.name),
                mark,
                fmt_latency(Some(o.elapsed_secs)),
                fmt_tps(o.tokens_per_second),
            ));
        }
        out.push('\n');
    }

    out
}

/// 终端彩色表格输出（供 CLI 使用）
pub fn render_terminal_table(results: &[ModelResult]) -> String {
    let mut out = String::new();

    out.push_str("\n===== 基准测试结果 =====\n\n");
    out.push_str(&format!(
        "{:<24} {:>10} {:>12} {:>14}\n",
        "模型", "得分", "平均延迟", "平均 tok/s"
    ));
    out.push_str(&"-".repeat(64));
    out.push('\n');

    for r in results {
        out.push_str(&format!(
            "{:<24} {:>10} {:>12} {:>14}\n",
            truncate(&r.model, 22),
            format!("{}/{}", r.score(), r.total()),
            fmt_latency(r.avg_latency()),
            fmt_tps(r.avg_tps()),
        ));
    }

    // 分类得分
    if results.len() == 1 {
        let r = &results[0];
        out.push_str(&format!("\n{} 分类得分\n", r.model));
        for (cat, correct, total) in r.category_scores() {
            out.push_str(&format!("  {:<12} {}/{}\n", cat, correct, total));
        }
    }

    out.push('\n');
    out
}

fn fmt_latency(v: Option<f64>) -> String {
    match v {
        Some(v) => format!("{:.2}s", v),
        None => "-".to_string(),
    }
}

fn fmt_tps(v: Option<f64>) -> String {
    match v {
        Some(v) => format!("{:.1}", v),
        None => "-".to_string(),
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let t: String = s.chars().take(max.saturating_sub(3)).collect();
        format!("{}...", t)
    }
}

fn escape_md(s: &str) -> String {
    s.replace('|', "\\|")
}