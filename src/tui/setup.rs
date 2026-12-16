//! setup 命令的内嵌 TUI：安装器检测状态实时呈现 + 多选。
//!
//! 检测子进程（`X --version`）在后台线程并行执行，结果经通道回传状态机；
//! 安装子进程继承 stdio（curl | bash / brew 等可能交互），须回终端执行
//! （见 `cli/setup.rs`），因此 TUI 只覆盖检测与选择。

use std::sync::Arc;
use std::time::Duration;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::crossterm::terminal;
use ratatui::Frame;
use tokio::sync::mpsc;

use crate::tui::widgets::{render_multiselect, MultiSelectState};
use crate::tui::{Input, Session, TuiRunError};

/// TUI 输入
pub struct SetupTuiInput {
    /// 安装器名称（与 SetupService 内部顺序一致，选中下标直接传回安装）
    pub names: Vec<String>,
    /// 异步检测第 idx 个安装器（阻塞子进程调用，将在后台线程执行）
    pub detect: Arc<dyn Fn(usize) -> Option<String> + Send + Sync>,
}

/// 状态机消息
#[derive(Debug)]
pub enum Message {
    Input(Input),
    /// 第 idx 个安装器检测完成（None = 未安装）
    Detected(usize, Option<String>),
}

/// 副作用请求（事件循环执行）
#[derive(Debug)]
pub enum Action {
    None,
    /// 开始安装选中的组件（下标对应输入的 names）
    Install(Vec<usize>),
    Quit,
}

/// 安装器检测状态
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallStatus {
    Detecting,
    Installed(String),
    Missing,
}

/// 状态
pub struct State {
    pub select: MultiSelectState,
    pub statuses: Vec<InstallStatus>,
}

impl State {
    pub fn new(names: Vec<String>) -> Self {
        let statuses = vec![InstallStatus::Detecting; names.len()];
        Self {
            select: MultiSelectState::new(names, &[]),
            statuses,
        }
    }

    pub fn update(&mut self, msg: Message) -> Action {
        match msg {
            Message::Input(Input::Tick | Input::Resize) => Action::None,
            Message::Input(Input::Key(key)) => self.handle_key(&key),
            Message::Detected(idx, version) => {
                if let Some(s) = self.statuses.get_mut(idx) {
                    *s = match version {
                        Some(v) => InstallStatus::Installed(v),
                        None => InstallStatus::Missing,
                    };
                }
                Action::None
            }
        }
    }

    fn handle_key(&mut self, key: &KeyEvent) -> Action {
        // Ctrl+C 退出
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return Action::Quit;
        }
        if self.select.handle_key(key) {
            return Action::None;
        }
        match key.code {
            KeyCode::Enter => {
                let selected = self.select.checked_indices();
                if selected.is_empty() {
                    Action::None
                } else {
                    Action::Install(selected)
                }
            }
            KeyCode::Esc => Action::Quit,
            _ => Action::None,
        }
    }

    /// 列表项后缀：实时检测状态（未安装时留空，避免噪音）
    pub fn status_suffix(&self, idx: usize) -> String {
        match &self.statuses[idx] {
            InstallStatus::Detecting => "  检测中…".to_string(),
            InstallStatus::Installed(v) => format!("  已安装: {}", v),
            InstallStatus::Missing => String::new(),
        }
    }
}

fn draw(f: &mut Frame, state: &State) {
    render_multiselect(
        f,
        f.area(),
        "选择要安装的前端开发工具",
        &state.select,
        "space 选中/取消  tab 全选可见  enter 开始安装  esc 退出  输入即过滤",
        &|idx| state.status_suffix(idx),
    );
}

/// 运行 setup TUI：返回 `Some(选中下标)` 表示开始安装，`None` 表示用户退出。
///
/// 终端不可用时返回 [`TuiRunError::Unavailable`]，由调用方回退问答模式。
pub async fn run(input: SetupTuiInput) -> Result<Option<Vec<usize>>, TuiRunError> {
    if input.names.is_empty() {
        return Ok(None);
    }
    let (_, term_h) = terminal::size().unwrap_or((80, 24));
    let height = 16u16.min(term_h.saturating_sub(2)).max(6);
    let mut session = Session::open(height)?;

    let (tx, mut rx) = mpsc::unbounded_channel::<Message>();
    let mut state = State::new(input.names);

    // 后台并行检测：每个安装器一个线程，完成后逐个回传
    for idx in 0..state.statuses.len() {
        let tx = tx.clone();
        let detect = input.detect.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Message::Detected(idx, detect(idx)));
        });
    }
    drop(tx); // 全部检测线程结束后通道关闭

    loop {
        session
            .draw(|f| draw(f, &state))
            .map_err(TuiRunError::Failed)?;

        let first = tokio::select! {
            input = session.next(Duration::from_millis(250)) => Message::Input(input),
            msg = rx.recv() => msg.unwrap_or(Message::Input(Input::Tick)),
        };
        let mut msgs = vec![first];
        while let Some(input) = session.try_input() {
            msgs.push(Message::Input(input));
        }
        while let Ok(msg) = rx.try_recv() {
            msgs.push(msg);
        }

        for msg in msgs {
            match state.update(msg) {
                Action::None => {}
                Action::Install(selected) => return Ok(Some(selected)),
                Action::Quit => return Ok(None),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::KeyCode as K;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn fixture() -> State {
        State::new(vec![
            "fnm".to_string(),
            "pnpm".to_string(),
            "bun".to_string(),
        ])
    }

    #[test]
    fn detected_updates_status() {
        let mut s = fixture();
        assert_eq!(s.statuses[0], InstallStatus::Detecting);
        s.update(Message::Detected(0, Some("22.1".to_string())));
        s.update(Message::Detected(1, None));
        assert_eq!(s.statuses[0], InstallStatus::Installed("22.1".to_string()));
        assert_eq!(s.statuses[1], InstallStatus::Missing);
        assert_eq!(s.statuses[2], InstallStatus::Detecting);
    }

    #[test]
    fn detected_out_of_range_ignored() {
        let mut s = fixture();
        s.update(Message::Detected(9, Some("x".to_string())));
        assert_eq!(s.statuses.len(), 3);
    }

    #[test]
    fn enter_without_selection_stays() {
        let mut s = fixture();
        assert!(matches!(
            s.update(Message::Input(Input::Key(key(K::Enter)))),
            Action::None
        ));
    }

    #[test]
    fn enter_returns_selected_indices() {
        let mut s = fixture();
        s.select.handle_key(&key(K::Char(' '))); // 选中第 0 项
        s.select.handle_key(&key(K::Down));
        s.select.handle_key(&key(K::Down));
        s.select.handle_key(&key(K::Char(' '))); // 选中第 2 项
        match s.update(Message::Input(Input::Key(key(K::Enter)))) {
            Action::Install(selected) => assert_eq!(selected, vec![0, 2]),
            other => panic!("预期 Install，实际 {:?}", other),
        }
    }

    #[test]
    fn esc_and_ctrl_c_quit() {
        let mut s = fixture();
        assert!(matches!(
            s.update(Message::Input(Input::Key(key(K::Esc)))),
            Action::Quit
        ));
        let ctrl_c = KeyEvent::new(K::Char('c'), KeyModifiers::CONTROL);
        assert!(matches!(
            s.update(Message::Input(Input::Key(ctrl_c))),
            Action::Quit
        ));
    }

    #[test]
    fn status_suffix_variants() {
        let mut s = fixture();
        assert_eq!(s.status_suffix(0), "  检测中…");
        s.update(Message::Detected(0, Some("1.0".to_string())));
        assert_eq!(s.status_suffix(0), "  已安装: 1.0");
        s.update(Message::Detected(1, None));
        assert_eq!(s.status_suffix(1), "");
    }

    #[test]
    fn renders_names_and_status() {
        let mut s = fixture();
        s.update(Message::Detected(0, Some("22.1".to_string())));
        s.select.handle_key(&key(K::Char(' ')));
        let mut terminal = ratatui::Terminal::new(TestBackend::new(80, 12)).unwrap();
        terminal.draw(|f| draw(f, &s)).unwrap();
        let out = buffer_to_string(terminal.backend().buffer());
        assert!(out.contains("选择要安装的前端开发工具"));
        assert!(out.contains("已选 1/3"));
        assert!(out.contains("fnm  已安装: 22.1"));
        assert!(out.contains("pnpm  检测中…"));
        assert!(out.contains("enter 开始安装"));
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
}
