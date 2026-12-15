//! bench 命令的内嵌 TUI：选模型 → 选题库 → 运行 → 报告。

pub mod state;
pub mod view;

use std::time::Duration;

use ratatui::crossterm::terminal;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::services::bench::config::{self, BenchConfig};
use crate::services::bench::ollama::{OllamaClient, OllamaModel};
use crate::services::bench::questions::{self, BenchQuestion};
use crate::services::bench::report;
use crate::services::bench::runner::run_bench;
use crate::tui::{Session, TuiRunError};

use state::{Action, Message, State};

/// TUI 展示用的模型条目
#[derive(Clone)]
pub struct ModelEntry {
    /// 模型名（传给 Ollama）
    pub name: String,
    /// 展示标签（含参数量/体积）
    pub label: String,
}

/// TUI 展示用的题库类别条目
#[derive(Clone)]
pub struct CategoryEntry {
    pub key: String,
    pub label: String,
    /// 该类别下的全部题目
    pub questions: Vec<BenchQuestion>,
}

/// bench TUI 的输入数据（会话开始前由 CLI 层准备好）
pub struct BenchTuiInput {
    /// Ollama 服务地址（展示用）
    pub host: String,
    pub models: Vec<ModelEntry>,
    pub categories: Vec<CategoryEntry>,
    /// 默认勾选的类别 key
    pub default_categories: Vec<String>,
}

/// 模型列表转展示条目（问答模式复用同一标签格式）
pub fn model_entries(models: &[OllamaModel]) -> Vec<ModelEntry> {
    models
        .iter()
        .map(|m| {
            let size = format_size(m.size);
            let label = match (&m.details.family, &m.details.parameter_size) {
                (Some(fam), Some(ps)) => format!("{} ({}, {})", m.name, fam, ps),
                _ => format!("{} ({})", m.name, size),
            };
            ModelEntry {
                name: m.name.clone(),
                label,
            }
        })
        .collect()
}

/// 配置转题库类别条目（内置类别按定义顺序，末尾附自定义题目）
pub fn category_entries(cfg: &BenchConfig) -> Vec<CategoryEntry> {
    let builtin = questions::builtin_questions();
    let custom: Vec<BenchQuestion> = cfg
        .questions
        .iter()
        .map(config::custom_to_question)
        .collect();

    let mut out = Vec::new();
    for cat in questions::CATEGORIES {
        let qs: Vec<BenchQuestion> = builtin
            .iter()
            .filter(|q| q.category == cat.key)
            .cloned()
            .collect();
        out.push(CategoryEntry {
            key: cat.key.to_string(),
            label: cat.label.to_string(),
            questions: qs,
        });
    }
    if !custom.is_empty() {
        out.push(CategoryEntry {
            key: "custom".to_string(),
            label: "自定义题目".to_string(),
            questions: custom,
        });
    }
    out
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

/// 运行 bench TUI 全流程。
///
/// 终端不可用时返回 [`TuiRunError::Unavailable`]，由调用方回退问答模式。
pub async fn run(
    input: BenchTuiInput,
    cfg: BenchConfig,
    client: OllamaClient,
) -> Result<(), TuiRunError> {
    // 视口高度随终端收缩，上限 24 行
    let (_, term_h) = terminal::size().unwrap_or((80, 24));
    let height = 24u16.min(term_h.saturating_sub(2)).max(6);
    let mut session = Session::open(height)?;

    let cancel = CancellationToken::new();
    let (tx, mut rx) = mpsc::unbounded_channel::<Message>();
    let mut state = State::new(input);

    loop {
        session
            .draw(|f| view::draw(f, &state))
            .map_err(TuiRunError::Failed)?;

        let first = tokio::select! {
            input = session.next(Duration::from_millis(250)) => Message::Input(input),
            msg = rx.recv() => msg.expect("发送端由本函数持有，通道不会关闭"),
        };
        let mut msgs = vec![first];
        // 排空积压：流式片段逐条重绘代价高，批量处理后一次重绘
        while let Some(input) = session.try_input() {
            msgs.push(Message::Input(input));
        }
        while let Ok(msg) = rx.try_recv() {
            msgs.push(msg);
        }

        for msg in msgs {
            match state.update(msg) {
                Action::None => {}
                Action::StartRun { models, questions } => {
                    spawn_bench_task(
                        cfg.clone(),
                        client.clone(),
                        models,
                        questions,
                        cancel.clone(),
                        tx.clone(),
                    );
                }
                Action::CancelRun => cancel.cancel(),
                Action::Save => {
                    let res =
                        report::save_markdown_report(&state.run.results).map_err(|e| e.to_string());
                    let _ = tx.send(Message::Saved(res));
                }
                Action::Quit => return Ok(()),
            }
        }
    }
}

/// 后台执行基准测试，进度与最终结果经通道回传状态机
fn spawn_bench_task(
    cfg: BenchConfig,
    client: OllamaClient,
    models: Vec<String>,
    questions: Vec<BenchQuestion>,
    cancel: CancellationToken,
    tx: mpsc::UnboundedSender<Message>,
) {
    tokio::spawn(async move {
        let progress_tx = tx.clone();
        let result = run_bench(
            &cfg,
            &client,
            &models,
            &questions,
            None,
            &cancel,
            move |p| {
                let _ = progress_tx.send(Message::Progress(p));
            },
        )
        .await;
        let _ = tx.send(Message::Done(result.map_err(|e| e.to_string())));
    });
}
