//! bench TUI 渲染：纯函数，从状态绘制到 Frame。

use std::time::Duration;

use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Gauge, Paragraph, Row, Table, Wrap};
use ratatui::Frame;

use crate::tui::widgets::render_multiselect;

use super::state::{Screen, State};

pub fn draw(f: &mut Frame, state: &State) {
    match state.screen {
        Screen::Models => render_multiselect(
            f,
            f.area(),
            "选择要测试的模型",
            &state.model_select,
            "space 选中/取消  tab 全选可见  enter 下一步  esc 退出  输入即过滤",
            &|_| String::new(),
        ),
        Screen::Questions => render_multiselect(
            f,
            f.area(),
            "选择题库",
            &state.question_select,
            "space 选中/取消  tab 全选可见  enter 开始测试  shift+tab 返回  esc 退出  输入即过滤",
            &|_| String::new(),
        ),
        Screen::Running => draw_running(f, state),
        Screen::Report => draw_report(f, state),
    }
}

fn draw_running(f: &mut Frame, state: &State) {
    let run = &state.run;
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(3),
            Constraint::Length(7),
            Constraint::Length(1),
        ])
        .split(f.area());

    let total = run.overall_total();
    let done = run.overall_done();
    let pct = done * 100 / total.max(1);
    let elapsed = run.started_at.elapsed();

    let mut header = vec![
        Span::from("Ollama 基准测试 ").bold(),
        Span::from(format!("{}  ", state.host)).dark_gray(),
        Span::from(format!(
            "进度 {}/{}  已用 {}",
            done,
            total,
            fmt_elapsed(elapsed)
        )),
    ];
    if done > 0 && !run.cancel_requested && done < total {
        let eta = elapsed.as_secs_f64() / done as f64 * (total - done) as f64;
        header.push(
            Span::from(format!(
                "  剩余约 {}",
                fmt_elapsed(Duration::from_secs_f64(eta))
            ))
            .dark_gray(),
        );
    }
    if run.cancel_requested {
        header.push(Span::from("  正在停止，保留已完成结果…").yellow());
    }
    f.render_widget(Line::from(header), chunks[0]);

    let gauge = Gauge::default()
        .gauge_style(Style::default().fg(Color::Cyan))
        .percent(pct as u16)
        .label(format!("{}%", pct));
    f.render_widget(gauge, chunks[1]);

    let rows = run.model_names.iter().map(|name| {
        let result = run.results.iter().find(|r| &r.model == name);
        let done_n = result.map(|r| r.outcomes.len()).unwrap_or(0);
        let score = result
            .map(|r| r.score().to_string())
            .unwrap_or_else(|| "-".into());
        let latency = result
            .and_then(|r| r.avg_latency())
            .map(|v| format!("{:.2}s", v))
            .unwrap_or_else(|| "-".into());
        let tps = result
            .and_then(|r| r.avg_tps())
            .map(|v| format!("{:.1}", v))
            .unwrap_or_else(|| "-".into());
        let status = if run.current.as_ref().map(|c| &c.model) == Some(name) {
            Span::from("▶ 运行中").cyan()
        } else if done_n >= run.questions_total {
            Span::from("完成").green()
        } else {
            Span::from("等待").dark_gray()
        };
        Row::new(vec![
            Cell::from(truncate(name, 20)),
            Cell::from(format!("{}/{}", done_n, run.questions_total)),
            Cell::from(score),
            Cell::from(latency),
            Cell::from(tps),
            Cell::from(status),
        ])
    });
    let table = Table::new(
        rows,
        [
            Constraint::Min(12),
            Constraint::Length(9),
            Constraint::Length(7),
            Constraint::Length(9),
            Constraint::Length(8),
            Constraint::Length(11),
        ],
    )
    .header(Row::new(vec!["模型", "完成", "得分", "延迟", "tok/s", "状态"]).bold())
    .block(Block::default().borders(Borders::ALL).title("模型进度"));
    f.render_widget(table, chunks[2]);

    let (title, body) = match &run.current {
        Some(cur) => (
            format!("当前题目 {} · {}", cur.model, cur.name),
            cur.preview.clone(),
        ),
        None => ("当前题目（等待下一题）".to_string(), "…".to_string()),
    };
    let preview = Paragraph::new(body)
        .wrap(Wrap { trim: false })
        .block(Block::default().borders(Borders::ALL).title(title));
    f.render_widget(preview, chunks[3]);

    f.render_widget(
        Line::from(Span::from("q 停止并保留结果").dark_gray()),
        chunks[4],
    );
}

fn draw_report(f: &mut Frame, state: &State) {
    let results = &state.run.results;
    let interrupted = results.iter().any(|r| r.interrupted);
    let selected = state.report_selected.min(results.len().saturating_sub(1));
    let cat_rows = results
        .get(selected)
        .map(|r| r.category_scores())
        .unwrap_or_default();

    // 表格与分类得分所需高度随内容收缩，并兜底终端高度
    let area = f.area();
    let table_h = ((results.len() + 3) as u16).min(area.height.saturating_sub(4));
    let cat_h = if cat_rows.is_empty() {
        0
    } else {
        ((cat_rows.len() + 2) as u16).min(area.height.saturating_sub(table_h + 2))
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(table_h),
            Constraint::Length(cat_h),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(area);

    let mut title_spans = vec![Span::from("基准测试结果").bold()];
    if interrupted {
        title_spans.push(Span::from("（已手动停止，以下为部分结果）").yellow());
    }
    f.render_widget(Line::from(title_spans), chunks[0]);

    let header = Row::new(vec!["模型", "得分", "平均延迟", "平均 tok/s"]).bold();
    let rows = results.iter().enumerate().map(|(i, r)| {
        let row = Row::new(vec![
            Cell::from(truncate(&r.model, 24)),
            Cell::from(format!("{}/{}", r.score(), r.total())),
            Cell::from(
                r.avg_latency()
                    .map(|v| format!("{:.2}s", v))
                    .unwrap_or_else(|| "-".into()),
            ),
            Cell::from(
                r.avg_tps()
                    .map(|v| format!("{:.1}", v))
                    .unwrap_or_else(|| "-".into()),
            ),
        ]);
        if i == selected {
            row.style(Style::default().bg(Color::DarkGray))
        } else {
            row
        }
    });
    let table = Table::new(
        rows,
        [
            Constraint::Min(16),
            Constraint::Length(9),
            Constraint::Length(11),
            Constraint::Length(12),
        ],
    )
    .header(header)
    .block(
        Block::default()
            .borders(Borders::ALL)
            .title("模型对比（↑↓ 切换）"),
    );
    f.render_widget(table, chunks[1]);

    if !cat_rows.is_empty() {
        if let Some(sel) = results.get(selected) {
            let cat_label = |key: &str| {
                state
                    .categories
                    .iter()
                    .find(|c| c.key == key)
                    .map(|c| c.label.clone())
                    .unwrap_or_else(|| key.to_string())
            };
            let mut lines = vec![Line::from(
                Span::from(format!("{} 分类得分", sel.model)).bold(),
            )];
            lines.extend(cat_rows.iter().map(|(key, correct, total)| {
                Line::from(Span::from(format!(
                    "  {}  {}/{}",
                    cat_label(key),
                    correct,
                    total
                )))
            }));
            f.render_widget(
                Paragraph::new(lines).block(Block::default().borders(Borders::ALL)),
                chunks[2],
            );
        }
    }

    let status = if let Some(res) = &state.save_result {
        match res {
            Ok(path) => Line::from(Span::from(format!("报告已保存: {}", path.display())).green()),
            Err(e) => Line::from(Span::from(format!("保存失败: {}", e)).red()),
        }
    } else if let Some(e) = &state.report_error {
        Line::from(Span::from(format!("错误: {}", e)).red())
    } else {
        Line::from("")
    };
    f.render_widget(status, chunks[3]);

    f.render_widget(
        Line::from(Span::from("s 保存报告  esc 退出").dark_gray()),
        chunks[4],
    );
}

fn fmt_elapsed(d: Duration) -> String {
    let secs = d.as_secs();
    format!("{}:{:02}", secs / 60, secs % 60)
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let t: String = s.chars().take(max.saturating_sub(1)).collect();
        format!("{}…", t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::bench::questions::{MatchMode, QuestionSource};
    use crate::services::bench::runner::{ModelResult, QuestionOutcome, QuestionProgress};
    use crate::tui::bench::state::{Message, RunState};
    use crate::tui::bench::{BenchTuiInput, CategoryEntry, ModelEntry};
    use crate::tui::Input;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{KeyCode, KeyModifiers};

    fn key(code: KeyCode) -> ratatui::crossterm::event::KeyEvent {
        ratatui::crossterm::event::KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn question_fixture(category: &str) -> crate::services::bench::questions::BenchQuestion {
        crate::services::bench::questions::BenchQuestion {
            category: category.to_string(),
            name: format!("{}-1", category),
            prompt: "1+1=?".to_string(),
            answer: "2".to_string(),
            match_mode: MatchMode::Numeric,
            source: QuestionSource::Builtin,
        }
    }

    fn fixture() -> State {
        State::new(BenchTuiInput {
            host: "http://localhost:11434".to_string(),
            models: vec![
                ModelEntry {
                    name: "m1".to_string(),
                    label: "m1 (4.7 GB)".to_string(),
                },
                ModelEntry {
                    name: "m2".to_string(),
                    label: "m2 (2.0 GB)".to_string(),
                },
            ],
            categories: vec![
                CategoryEntry {
                    key: "math".to_string(),
                    label: "数学推理".to_string(),
                    questions: vec![question_fixture("math")],
                },
                CategoryEntry {
                    key: "code".to_string(),
                    label: "代码能力".to_string(),
                    questions: vec![question_fixture("code")],
                },
            ],
            default_categories: vec!["math".to_string()],
        })
    }

    /// 已全选模型并进入 Questions 的状态
    fn questions_fixture() -> State {
        let mut s = fixture();
        s.model_select.handle_key(&key(KeyCode::Tab));
        s.update(Message::Input(Input::Key(key(KeyCode::Enter))));
        s
    }

    /// 已全选模型并进入 Running 的状态
    fn started_fixture() -> State {
        let mut s = questions_fixture();
        s.update(Message::Input(Input::Key(key(KeyCode::Enter))));
        s
    }

    fn outcome(
        category: &str,
        result: crate::services::bench::questions::JudgeResult,
    ) -> QuestionOutcome {
        QuestionOutcome {
            question: question_fixture(category),
            response: String::new(),
            result,
            elapsed_secs: 1.0,
            tokens_per_second: Some(10.0),
            prompt_tokens: None,
            completion_tokens: None,
        }
    }

    fn render(state: &State, w: u16, h: u16) -> String {
        let mut terminal = ratatui::Terminal::new(TestBackend::new(w, h)).unwrap();
        terminal.draw(|f| draw(f, state)).unwrap();
        buffer_to_string(terminal.backend().buffer())
    }

    /// 重建缓冲文本：宽字符的后续单元格被 reset 为空格，按显示宽度跳过
    fn buffer_to_string(buffer: &ratatui::buffer::Buffer) -> String {
        use unicode_width::UnicodeWidthStr;

        let mut out = String::new();
        for y in 0..buffer.area.height {
            let mut x = 0u16;
            while x < buffer.area.width {
                let symbol = buffer[(x, y)].symbol();
                out.push_str(symbol);
                x += symbol.width().max(1) as u16;
            }
            out.push('\n');
        }
        out
    }

    #[test]
    fn models_screen_renders_checked_and_filter() {
        let mut s = fixture();
        s.model_select.handle_key(&key(KeyCode::Char(' ')));
        let out = render(&s, 80, 16);
        assert!(out.contains("选择要测试的模型"));
        assert!(out.contains("已选 1/2"));
        assert!(out.contains("[✓] m1"));
        assert!(out.contains("[ ] m2"));
        assert!(out.contains("enter 下一步"));
    }

    #[test]
    fn questions_screen_renders_default_checked() {
        let s = questions_fixture();
        let out = render(&s, 80, 16);
        assert!(out.contains("选择题库"));
        assert!(out.contains("[✓] 数学推理"));
        assert!(out.contains("[ ] 代码能力"));
        assert!(out.contains("shift+tab 返回"));
    }

    #[test]
    fn running_screen_renders_progress_and_preview() {
        let mut s = started_fixture();
        let q = question_fixture("math");
        s.update(Message::Progress(QuestionProgress::Started {
            model: "m1".to_string(),
            index: 0,
            total: 1,
            question: q.clone(),
        }));
        s.update(Message::Progress(QuestionProgress::Chunk {
            model: "m1".to_string(),
            text: "答案是 42".to_string(),
        }));
        let out = render(&s, 80, 24);
        assert!(out.contains("Ollama 基准测试"));
        assert!(out.contains("模型进度"));
        assert!(out.contains("▶ 运行中"));
        assert!(out.contains("当前题目 m1 · math-1"));
        assert!(out.contains("答案是 42"));
        assert!(out.contains("q 停止并保留结果"));
    }

    #[test]
    fn running_screen_shows_stopping_hint() {
        let mut s = started_fixture();
        s.update(Message::Input(Input::Key(key(KeyCode::Char('q')))));
        let out = render(&s, 80, 24);
        assert!(out.contains("正在停止"));
    }

    #[test]
    fn report_screen_renders_scores_and_partial_note() {
        let mut s = started_fixture();
        s.run = RunState::new(vec!["m1".to_string(), "m2".to_string()], 2);
        s.run.results.push(ModelResult {
            model: "m1".to_string(),
            outcomes: vec![
                outcome("math", crate::services::bench::questions::JudgeResult::Pass),
                outcome("code", crate::services::bench::questions::JudgeResult::Fail),
            ],
            interrupted: false,
        });
        s.run.results.push(ModelResult {
            model: "m2".to_string(),
            outcomes: vec![outcome(
                "math",
                crate::services::bench::questions::JudgeResult::Pass,
            )],
            interrupted: true,
        });
        let results = std::mem::take(&mut s.run.results);
        s.update(Message::Done(Ok(results)));
        let out = render(&s, 80, 24);
        assert!(out.contains("基准测试结果"));
        assert!(out.contains("已手动停止"));
        assert!(out.contains("模型对比"));
        assert!(out.contains("1/2"));
        assert!(out.contains("数学推理"));
        assert!(out.contains("s 保存报告"));
    }

    #[test]
    fn report_screen_shows_save_result_and_error() {
        let mut s = started_fixture();
        s.update(Message::Done(Err("Ollama 断开".to_string())));
        let out = render(&s, 80, 24);
        assert!(out.contains("错误: Ollama 断开"));

        s.update(Message::Saved(Ok(std::path::PathBuf::from("/tmp/r.md"))));
        let out = render(&s, 80, 24);
        assert!(out.contains("报告已保存: /tmp/r.md"));
    }

    #[test]
    fn narrow_terminal_does_not_panic() {
        let mut s = started_fixture();
        s.update(Message::Progress(QuestionProgress::Started {
            model: "m1".to_string(),
            index: 0,
            total: 1,
            question: question_fixture("math"),
        }));
        render(&s, 30, 8);
        render(&s, 10, 6);
    }
}
