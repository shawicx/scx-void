//! setup 命令的内嵌 TUI:两级多选(选分组 → 选组件),检测状态实时呈现。
//!
//! 检测子进程(`X --version`)在后台线程并行执行,结果经通道回传状态机;
//! 安装子进程继承 stdio(curl | bash / brew 等可能交互),须回终端执行
//! (见 `cli/setup.rs`),因此 TUI 只覆盖检测与选择。

use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::Frame;
use tokio::sync::mpsc;

use crate::tui::widgets::{render_multiselect, MultiSelectState};
use crate::tui::{Input, Session, TuiRunError};

/// 分组条目(标题 + 注册表下标区间)
pub struct GroupEntry {
    pub title: String,
    pub range: Range<usize>,
}

/// TUI 输入
pub struct SetupTuiInput {
    /// 组件名(与 SetupService 注册表顺序一致,选中下标直接传回安装)
    pub names: Vec<String>,
    /// 分组列表(连续区间)
    pub groups: Vec<GroupEntry>,
    /// 每个组件的分组标题
    pub group_titles: Vec<String>,
    /// 每个组件的依赖展示名
    pub deps: Vec<Vec<String>>,
    /// 每个组件是否为手动安装
    pub manual: Vec<bool>,
    /// 每个组件是否为推荐项(进入组件屏时预勾选)
    pub recommended: Vec<bool>,
    /// 异步检测第 idx 个组件(阻塞子进程调用,将在后台线程执行)
    pub detect: Arc<dyn Fn(usize) -> Option<String> + Send + Sync>,
}

/// 状态机消息
#[derive(Debug)]
pub enum Message {
    Input(Input),
    /// 第 idx 个组件检测完成(None = 未安装)
    Detected(usize, Option<String>),
}

/// 副作用请求(事件循环执行)
#[derive(Debug)]
pub enum Action {
    None,
    /// 开始安装选中的组件(全局下标,对应输入的 names)
    Install(Vec<usize>),
    Quit,
}

/// 组件检测状态
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallStatus {
    Detecting,
    Installed(String),
    Missing,
}

/// 屏幕流转:选分组 → 选组件
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Groups,
    Components,
}

/// 状态
pub struct State {
    pub screen: Screen,
    pub group_select: MultiSelectState,
    /// 组件屏的多选(局部下标,经 local_to_global 映射)
    pub select: MultiSelectState,
    pub statuses: Vec<InstallStatus>,
    pub groups: Vec<GroupEntry>,
    /// 组件屏标题(含所选分组名)
    pub component_title: String,
    names: Vec<String>,
    group_titles: Vec<String>,
    deps: Vec<Vec<String>>,
    manual: Vec<bool>,
    recommended: Vec<bool>,
    /// 组件屏局部下标 → 全局下标
    local_to_global: Vec<usize>,
}

impl State {
    pub fn new(input: SetupTuiInput) -> Self {
        let statuses = vec![InstallStatus::Detecting; input.names.len()];
        let group_labels: Vec<String> = input.groups.iter().map(|g| g.title.clone()).collect();
        Self {
            screen: Screen::Groups,
            group_select: MultiSelectState::new(group_labels, &[]),
            select: MultiSelectState::new(Vec::new(), &[]),
            statuses,
            groups: input.groups,
            component_title: String::new(),
            names: input.names,
            group_titles: input.group_titles,
            deps: input.deps,
            manual: input.manual,
            recommended: input.recommended,
            local_to_global: Vec::new(),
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
        match self.screen {
            Screen::Groups => {
                if self.group_select.handle_key(key) {
                    return Action::None;
                }
                match key.code {
                    KeyCode::Enter => {
                        let chosen = self.group_select.checked_indices();
                        if chosen.is_empty() {
                            return Action::None;
                        }
                        self.enter_components(&chosen);
                        Action::None
                    }
                    KeyCode::Esc => Action::Quit,
                    _ => Action::None,
                }
            }
            Screen::Components => {
                if self.select.handle_key(key) {
                    return Action::None;
                }
                match key.code {
                    KeyCode::BackTab => {
                        self.screen = Screen::Groups;
                        Action::None
                    }
                    KeyCode::Enter => {
                        let local = self.select.checked_indices();
                        if local.is_empty() {
                            return Action::None;
                        }
                        let global = local.into_iter().map(|i| self.local_to_global[i]).collect();
                        Action::Install(global)
                    }
                    KeyCode::Esc => Action::Quit,
                    _ => Action::None,
                }
            }
        }
    }

    /// 由所选分组构建组件屏(局部下标 + 预勾选推荐项)
    fn enter_components(&mut self, group_idxs: &[usize]) {
        let mut local: Vec<usize> = Vec::new();
        for gi in group_idxs {
            local.extend(self.groups[*gi].range.clone());
        }
        local.sort_unstable();
        local.dedup();

        let items: Vec<String> = local.iter().map(|&g| self.names[g].clone()).collect();
        let defaults: Vec<usize> = local
            .iter()
            .enumerate()
            .filter(|&(_, &g)| self.recommended[g])
            .map(|(i, _)| i)
            .collect();
        let titles: Vec<&str> = group_idxs
            .iter()
            .map(|&gi| self.groups[gi].title.as_str())
            .collect();

        self.component_title = format!("选择要安装的组件({})", titles.join(" · "));
        self.select = MultiSelectState::new(items, &defaults);
        self.local_to_global = local;
        self.screen = Screen::Components;
    }

    /// 分组行后缀:聚合检测状态
    pub fn group_suffix(&self, group_idx: usize) -> String {
        let range = self.groups[group_idx].range.clone();
        let total = range.len();
        let mut installed = 0;
        let mut detecting = false;
        for idx in range {
            match &self.statuses[idx] {
                InstallStatus::Detecting => detecting = true,
                InstallStatus::Installed(_) => installed += 1,
                InstallStatus::Missing => {}
            }
        }
        if detecting {
            format!("  {} 个组件 · 检测中…", total)
        } else {
            format!("  {} 个组件 · {} 已安装", total, installed)
        }
    }

    /// 组件行后缀:分组 · 检测状态 · 依赖
    ///
    /// 手动安装项(无自动通道)同样显示真实检测状态,未安装时额外标注
    /// "需手动",避免把安装方式误当成安装状态
    pub fn component_suffix(&self, local_idx: usize) -> String {
        let g = self.local_to_global[local_idx];
        let status = match &self.statuses[g] {
            InstallStatus::Detecting => "检测中…".to_string(),
            InstallStatus::Installed(v) => format!("已安装: {}", v),
            InstallStatus::Missing => {
                if self.manual[g] {
                    "未安装(需手动)".to_string()
                } else {
                    "未安装".to_string()
                }
            }
        };
        let mut suffix = format!("  {} · {}", self.group_titles[g], status);
        if !self.deps[g].is_empty() {
            suffix.push_str(&format!(" · 依赖: {}", self.deps[g].join(", ")));
        }
        suffix
    }
}

fn draw(f: &mut Frame, state: &State) {
    match state.screen {
        Screen::Groups => render_multiselect(
            f,
            f.area(),
            "选择要安装的环境分组",
            &state.group_select,
            "space 选中/取消  tab 全选  enter 选择组件  esc 退出  输入即过滤",
            &|idx| state.group_suffix(idx),
        ),
        Screen::Components => render_multiselect(
            f,
            f.area(),
            &state.component_title,
            &state.select,
            "space 选中/取消  tab 全选可见  enter 开始安装  shift+tab 返回  esc 退出  输入即过滤",
            &|idx| state.component_suffix(idx),
        ),
    }
}

/// 运行 setup TUI:返回 `Some(全局下标)` 表示开始安装,`None` 表示用户退出。
///
/// 终端不可用时返回 [`TuiRunError::Unavailable`],由调用方回退问答模式。
pub async fn run(input: SetupTuiInput) -> Result<Option<Vec<usize>>, TuiRunError> {
    if input.names.is_empty() {
        return Ok(None);
    }
    let (_, term_h) = ratatui::crossterm::terminal::size().unwrap_or((80, 24));
    // 组件屏最多 11 项 + 标题/过滤/提示 3 行,留 2 行余量
    let height = 18u16.min(term_h.saturating_sub(2)).max(6);
    let mut session = Session::open(height)?;

    let (tx, mut rx) = mpsc::unbounded_channel::<Message>();
    let detect = Arc::clone(&input.detect);
    let mut state = State::new(input);

    // 后台并行检测:每个组件一个线程,完成后逐个回传
    for idx in 0..state.statuses.len() {
        let tx = tx.clone();
        let detect = Arc::clone(&detect);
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

    fn input_fixture() -> SetupTuiInput {
        SetupTuiInput {
            names: vec!["Zed", "Cursor", "fnm"]
                .into_iter()
                .map(String::from)
                .collect(),
            groups: vec![
                GroupEntry {
                    title: "AI IDE".to_string(),
                    range: 0..2,
                },
                GroupEntry {
                    title: "Node.js / 前端".to_string(),
                    range: 2..3,
                },
            ],
            group_titles: vec!["AI IDE", "AI IDE", "Node.js / 前端"]
                .into_iter()
                .map(String::from)
                .collect(),
            deps: vec![Vec::new(), Vec::new(), vec!["Node.js (LTS)".to_string()]],
            manual: vec![false, true, false],
            recommended: vec![true, false, false],
            detect: Arc::new(|_| None),
        }
    }

    fn fixture() -> State {
        State::new(input_fixture())
    }

    /// 已选中分组 0 并进入组件屏的状态
    fn components_fixture() -> State {
        let mut s = fixture();
        s.group_select.handle_key(&key(K::Char(' '))); // 选中分组 0
        s.update(Message::Input(Input::Key(key(K::Enter))));
        s
    }

    #[test]
    fn detected_updates_status() {
        let mut s = fixture();
        assert_eq!(s.statuses[0], InstallStatus::Detecting);
        s.update(Message::Detected(0, Some("0.210".to_string())));
        s.update(Message::Detected(2, None));
        assert_eq!(s.statuses[0], InstallStatus::Installed("0.210".to_string()));
        assert_eq!(s.statuses[2], InstallStatus::Missing);
        assert_eq!(s.statuses[1], InstallStatus::Detecting);
    }

    #[test]
    fn detected_out_of_range_ignored() {
        let mut s = fixture();
        s.update(Message::Detected(9, Some("x".to_string())));
        assert_eq!(s.statuses.len(), 3);
    }

    #[test]
    fn group_enter_requires_selection() {
        let mut s = fixture();
        assert!(matches!(
            s.update(Message::Input(Input::Key(key(K::Enter)))),
            Action::None
        ));
        assert_eq!(s.screen, Screen::Groups);
    }

    #[test]
    fn enter_components_prechecks_recommended() {
        let mut s = components_fixture();
        assert_eq!(s.screen, Screen::Components);
        assert_eq!(s.select.total(), 2);
        // Zed(局部 0)为推荐项,已预勾选
        assert_eq!(s.select.checked_indices(), vec![0]);
        assert_eq!(s.local_to_global, vec![0, 1]);
        assert!(s.component_title.contains("AI IDE"));
    }

    #[test]
    fn backtab_returns_to_groups() {
        let mut s = components_fixture();
        s.update(Message::Input(Input::Key(key(K::BackTab))));
        assert_eq!(s.screen, Screen::Groups);
    }

    #[test]
    fn components_enter_returns_global_indices() {
        let mut s = components_fixture();
        // 取消 Zed,勾选 Cursor(局部 1 → 全局 1)
        s.select.handle_key(&key(K::Char(' '))); // 取消勾选局部 0
        s.select.handle_key(&key(K::Down));
        s.select.handle_key(&key(K::Char(' '))); // 勾选局部 1
        match s.update(Message::Input(Input::Key(key(K::Enter)))) {
            Action::Install(selected) => assert_eq!(selected, vec![1]),
            other => panic!("预期 Install,实际 {:?}", other),
        }
    }

    #[test]
    fn components_enter_without_selection_stays() {
        let mut s = components_fixture();
        s.select.handle_key(&key(K::Char(' '))); // 取消预勾选的 Zed
        assert!(matches!(
            s.update(Message::Input(Input::Key(key(K::Enter)))),
            Action::None
        ));
    }

    #[test]
    fn esc_quits_on_both_screens() {
        let mut s = fixture();
        assert!(matches!(
            s.update(Message::Input(Input::Key(key(K::Esc)))),
            Action::Quit
        ));
        let mut s2 = components_fixture();
        assert!(matches!(
            s2.update(Message::Input(Input::Key(key(K::Esc)))),
            Action::Quit
        ));
    }

    #[test]
    fn ctrl_c_quits() {
        let mut s = fixture();
        let ctrl_c = KeyEvent::new(K::Char('c'), KeyModifiers::CONTROL);
        assert!(matches!(
            s.update(Message::Input(Input::Key(ctrl_c))),
            Action::Quit
        ));
    }

    #[test]
    fn group_suffix_aggregates_status() {
        let mut s = fixture();
        assert_eq!(s.group_suffix(0), "  2 个组件 · 检测中…");
        s.update(Message::Detected(0, Some("0.210".to_string())));
        s.update(Message::Detected(1, None));
        assert_eq!(s.group_suffix(0), "  2 个组件 · 1 已安装");
        s.update(Message::Detected(2, None));
        assert_eq!(s.group_suffix(1), "  1 个组件 · 0 已安装");
    }

    #[test]
    fn component_suffix_shows_group_status_deps() {
        let mut s = components_fixture();
        s.update(Message::Detected(0, Some("0.210".to_string())));
        // 局部 0 = Zed(已安装)
        assert_eq!(s.component_suffix(0), "  AI IDE · 已安装: 0.210");
        // 局部 1 = Cursor(手动安装项,未安装时仍显示真实状态并标注"需手动")
        s.update(Message::Detected(1, None));
        assert_eq!(s.component_suffix(1), "  AI IDE · 未安装(需手动)");
        // 手动项安装后与普通项一致
        s.update(Message::Detected(1, Some("2026.1".to_string())));
        assert_eq!(s.component_suffix(1), "  AI IDE · 已安装: 2026.1");
    }

    #[test]
    fn component_suffix_shows_deps_and_missing() {
        let mut s = fixture();
        s.group_select.handle_key(&key(K::Char(' ')));
        s.group_select.handle_key(&key(K::Down));
        s.group_select.handle_key(&key(K::Char(' '))); // 同时选分组 1
        s.update(Message::Input(Input::Key(key(K::Enter))));
        // fnm 为局部 2
        s.update(Message::Detected(2, None));
        assert_eq!(
            s.component_suffix(2),
            "  Node.js / 前端 · 未安装 · 依赖: Node.js (LTS)"
        );
    }

    #[test]
    fn renders_groups_and_components() {
        let mut s = fixture();
        s.update(Message::Detected(0, Some("0.210".to_string())));
        s.group_select.handle_key(&key(K::Char(' ')));
        let mut terminal = ratatui::Terminal::new(TestBackend::new(100, 12)).unwrap();
        terminal.draw(|f| draw(f, &s)).unwrap();
        let out = buffer_to_string(terminal.backend().buffer());
        assert!(out.contains("选择要安装的环境分组"));
        assert!(out.contains("已选 1/2"));
        assert!(out.contains("AI IDE"));
        assert!(out.contains("2 个组件 · 检测中…"));
        assert!(out.contains("enter 选择组件"));

        // 进入组件屏后渲染组件与状态
        s.update(Message::Input(Input::Key(key(K::Enter))));
        let mut terminal = ratatui::Terminal::new(TestBackend::new(100, 12)).unwrap();
        terminal.draw(|f| draw(f, &s)).unwrap();
        let out = buffer_to_string(terminal.backend().buffer());
        assert!(out.contains("选择要安装的组件(AI IDE)"));
        assert!(out.contains("Zed"));
        assert!(out.contains("AI IDE · 已安装: 0.210"));
        assert!(out.contains("shift+tab 返回"));
    }

    /// 重建缓冲文本:宽字符的后续单元格被 reset 为空格,按显示宽度跳过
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
