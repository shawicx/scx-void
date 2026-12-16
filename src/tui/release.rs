//! release 命令的内嵌 TUI：单屏表单完成发布选项确认。
//!
//! 表单字段：项目（←→ 切换）、递增类型（实时预览新版本与 tag）、
//! npm 发布（仅 Node 项目）、git 推送。回车提交后 TUI 退出，
//! git/npm 子进程在正常终端执行（见 `cli/release.rs`）。

use std::time::Duration;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::crossterm::terminal;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::Stylize;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use semver::Version;

use crate::services::release::detect::{DetectedProject, ProjectKind};
use crate::services::release::version::{self, BumpKind};
use crate::tui::{Input, Session, TuiRunError};

/// 候选项目（含当前版本，供预览）
pub struct ProjectEntry {
    pub project: DetectedProject,
    pub current_version: Version,
}

/// TUI 输入
pub struct ReleaseTuiInput {
    /// 候选项目（已按 --path/--type 过滤）
    pub projects: Vec<ProjectEntry>,
    /// 当前目录所在项目下标（默认选中）
    pub cwd_project: Option<usize>,
    /// 预设递增类型下标（0 patch / 1 minor / 2 major）
    pub bump_default: usize,
    /// 预设 npm 发布开关（仅 Node 项目可调）
    pub publish_default: bool,
    /// 预设 git 推送开关
    pub push_default: bool,
}

/// TUI 产出：用户确认的发布选项
pub struct ReleaseChoice {
    pub project: DetectedProject,
    pub current_version: Version,
    pub bump: BumpKind,
    /// 仅 Node 项目生效
    pub publish: bool,
    pub push: bool,
}

/// 表单字段（npm 字段在非 Node 项目下隐藏，不参与聚焦）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Project,
    Bump,
    Publish,
    Push,
}

/// 状态机消息
#[derive(Debug)]
pub enum Message {
    Input(Input),
}

/// 副作用请求
#[derive(Debug)]
pub enum Action {
    None,
    Submit,
    Quit,
}

/// 状态
pub struct State {
    pub projects: Vec<ProjectEntry>,
    pub project_idx: usize,
    pub bump_idx: usize,
    pub publish: bool,
    pub push: bool,
    pub focus: Field,
}

const BUMPS: [BumpKind; 3] = [BumpKind::Patch, BumpKind::Minor, BumpKind::Major];

impl State {
    pub fn new(input: ReleaseTuiInput) -> Self {
        let len = input.projects.len();
        Self {
            project_idx: input.cwd_project.unwrap_or(0).min(len.saturating_sub(1)),
            bump_idx: input.bump_default.min(BUMPS.len() - 1),
            publish: input.publish_default,
            push: input.push_default,
            focus: Field::Project,
            projects: input.projects,
        }
    }

    pub fn selected(&self) -> &ProjectEntry {
        &self.projects[self.project_idx]
    }

    pub fn bump_kind(&self) -> BumpKind {
        BUMPS[self.bump_idx]
    }

    /// npm 字段仅对 Node 项目可见（其余项目类型不涉及 npm 发布）
    pub fn publish_visible(&self) -> bool {
        self.selected().project.kind == ProjectKind::Node
    }

    pub fn update(&mut self, msg: Message) -> Action {
        match msg {
            Message::Input(Input::Tick | Input::Resize) => Action::None,
            Message::Input(Input::Key(key)) => self.handle_key(&key),
        }
    }

    fn handle_key(&mut self, key: &KeyEvent) -> Action {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return Action::Quit;
        }
        match key.code {
            KeyCode::Up | KeyCode::BackTab => {
                self.focus = self.prev_focus();
                Action::None
            }
            KeyCode::Down | KeyCode::Tab => {
                self.focus = self.next_focus();
                Action::None
            }
            KeyCode::Left => {
                self.adjust_value(false);
                Action::None
            }
            KeyCode::Right => {
                self.adjust_value(true);
                Action::None
            }
            KeyCode::Enter => Action::Submit,
            KeyCode::Esc => Action::Quit,
            _ => Action::None,
        }
    }

    fn next_focus(&self) -> Field {
        match self.focus {
            Field::Project => Field::Bump,
            Field::Bump => {
                if self.publish_visible() {
                    Field::Publish
                } else {
                    Field::Push
                }
            }
            Field::Publish => Field::Push,
            Field::Push => Field::Project,
        }
    }

    fn prev_focus(&self) -> Field {
        match self.focus {
            Field::Project => Field::Push,
            Field::Bump => Field::Project,
            Field::Publish => Field::Bump,
            Field::Push => {
                if self.publish_visible() {
                    Field::Publish
                } else {
                    Field::Bump
                }
            }
        }
    }

    /// ←→ 修改当前字段的值
    fn adjust_value(&mut self, forward: bool) {
        match self.focus {
            Field::Project => {
                if self.projects.len() > 1 {
                    self.project_idx = self.cycle(self.project_idx, self.projects.len(), forward);
                }
            }
            Field::Bump => {
                self.bump_idx = self.cycle(self.bump_idx, BUMPS.len(), forward);
            }
            Field::Publish => self.publish = !self.publish,
            Field::Push => self.push = !self.push,
        }
    }

    fn cycle(&self, idx: usize, len: usize, forward: bool) -> usize {
        if len <= 1 {
            return idx;
        }
        if forward {
            (idx + 1) % len
        } else {
            (idx + len - 1) % len
        }
    }

    /// 产出提交选项；npm 开关对非 Node 项目强制关闭
    pub fn choice(&self) -> ReleaseChoice {
        ReleaseChoice {
            project: self.selected().project.clone(),
            current_version: self.selected().current_version.clone(),
            bump: self.bump_kind(),
            publish: self.publish_visible() && self.publish,
            push: self.push,
        }
    }
}

fn draw(f: &mut Frame, state: &State) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .split(f.area());

    let marker = |focused: bool| {
        if focused {
            Span::from("❯ ").cyan().bold()
        } else {
            Span::from("  ")
        }
    };
    let label = |text: &str, focused: bool| {
        if focused {
            Span::from(format!("{}  ", text)).bold()
        } else {
            Span::from(format!("{}  ", text))
        }
    };

    let entry = state.selected();
    let mut lines = Vec::new();

    // 项目
    let mut project_line = vec![
        marker(state.focus == Field::Project),
        label("项目", state.focus == Field::Project),
        Span::from(format!(
            "{} · {}",
            entry.project.kind.as_str(),
            entry.project.display_path()
        ))
        .cyan(),
    ];
    if state.projects.len() > 1 {
        project_line.push(Span::from("（←→ 切换）").dark_gray());
    }
    lines.push(Line::from(project_line));

    // 递增类型
    lines.push(Line::from(vec![
        marker(state.focus == Field::Bump),
        label("递增类型", state.focus == Field::Bump),
        Span::from(state.bump_kind().as_str()).cyan(),
        Span::from("（←→ 切换）").dark_gray(),
    ]));

    // 版本预览（信息行，不可聚焦）
    let new_version = version::bump(&entry.current_version, state.bump_kind());
    let tag = entry.project.tag_for(&new_version);
    lines.push(Line::from(vec![
        Span::from("  "),
        label("版本预览", false),
        Span::from(format!("{} → {}", entry.current_version, new_version)),
        Span::from(format!("（tag: {}）", tag)).dark_gray(),
    ]));

    // npm 发布（仅 Node 项目）
    if state.publish_visible() {
        lines.push(Line::from(vec![
            marker(state.focus == Field::Publish),
            label("npm 发布", state.focus == Field::Publish),
            Span::from(if state.publish { "是" } else { "否" }).cyan(),
        ]));
    } else {
        lines.push(Line::from(vec![
            Span::from("  "),
            label("npm 发布", false),
            Span::from("—（非 Node 项目）").dark_gray(),
        ]));
    }

    // git 推送
    lines.push(Line::from(vec![
        marker(state.focus == Field::Push),
        label("git 推送", state.focus == Field::Push),
        Span::from(if state.push { "是" } else { "否" }).cyan(),
    ]));

    f.render_widget(Paragraph::new(lines), chunks[1]);
    f.render_widget(
        Line::from(Span::from("←→ 修改  ↑↓/tab 切换  enter 开始发布  esc 退出").dark_gray()),
        chunks[2],
    );
}

/// 运行 release TUI：返回 `Some(选项)` 表示确认发布，`None` 表示用户退出。
///
/// 终端不可用时返回 [`TuiRunError::Unavailable`]，由调用方回退问答模式。
pub async fn run(input: ReleaseTuiInput) -> Result<Option<ReleaseChoice>, TuiRunError> {
    if input.projects.is_empty() {
        return Err(TuiRunError::Failed(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "无候选项目",
        )));
    }
    let (_, term_h) = terminal::size().unwrap_or((80, 24));
    let height = 12u16.min(term_h.saturating_sub(2)).max(8);
    let mut session = Session::open(height)?;
    let mut state = State::new(input);

    loop {
        session
            .draw(|f| draw(f, &state))
            .map_err(TuiRunError::Failed)?;

        let msg = Message::Input(session.next(Duration::from_millis(250)).await);
        match state.update(msg) {
            Action::None => {}
            Action::Submit => return Ok(Some(state.choice())),
            Action::Quit => return Ok(None),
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

    fn entry(kind: ProjectKind, rel_dir: &str, version: &str) -> ProjectEntry {
        ProjectEntry {
            project: DetectedProject {
                kind,
                rel_dir: rel_dir.to_string(),
                manifest: None,
            },
            current_version: Version::parse(version).unwrap(),
        }
    }

    fn node_input() -> ReleaseTuiInput {
        ReleaseTuiInput {
            projects: vec![entry(ProjectKind::Node, ".", "0.1.0")],
            cwd_project: None,
            bump_default: 0,
            publish_default: true,
            push_default: true,
        }
    }

    #[test]
    fn defaults_and_focus() {
        let s = State::new(node_input());
        assert_eq!(s.focus, Field::Project);
        assert_eq!(s.project_idx, 0);
        assert!(s.publish_visible());
        assert!(s.publish);
        assert!(s.push);
    }

    #[test]
    fn cwd_project_default_selected() {
        let input = ReleaseTuiInput {
            projects: vec![
                entry(ProjectKind::Node, "packages/cli", "1.0.0"),
                entry(ProjectKind::Tauri, "apps/desktop", "2.0.0"),
            ],
            cwd_project: Some(1),
            bump_default: 1,
            publish_default: false,
            push_default: false,
        };
        let s = State::new(input);
        assert_eq!(s.project_idx, 1);
        assert_eq!(s.bump_idx, 1);
        assert!(!s.publish); // 非 Node 项目下开关值将被提交时强制关闭
        assert_eq!(s.selected().project.rel_dir, "apps/desktop");
    }

    #[test]
    fn focus_skips_publish_for_non_node() {
        let input = ReleaseTuiInput {
            projects: vec![entry(ProjectKind::Swift, "MacApp", "1.0.0")],
            cwd_project: None,
            bump_default: 0,
            publish_default: true,
            push_default: true,
        };
        let mut s = State::new(input);
        assert!(!s.publish_visible());
        s.update(Message::Input(Input::Key(key(K::Down)))); // Bump
        s.update(Message::Input(Input::Key(key(K::Down)))); // 跳过 Publish → Push
        assert_eq!(s.focus, Field::Push);
        s.update(Message::Input(Input::Key(key(K::Down)))); // 回到 Project
        assert_eq!(s.focus, Field::Project);
    }

    #[test]
    fn arrows_cycle_project_and_bump() {
        let input = ReleaseTuiInput {
            projects: vec![
                entry(ProjectKind::Node, "packages/cli", "1.0.0"),
                entry(ProjectKind::Tauri, "apps/desktop", "2.0.0"),
            ],
            cwd_project: None,
            bump_default: 0,
            publish_default: true,
            push_default: true,
        };
        let mut s = State::new(input);
        s.update(Message::Input(Input::Key(key(K::Right))));
        assert_eq!(s.project_idx, 1);
        s.update(Message::Input(Input::Key(key(K::Left))));
        assert_eq!(s.project_idx, 0);

        s.update(Message::Input(Input::Key(key(K::Down)))); // Bump
        s.update(Message::Input(Input::Key(key(K::Right))));
        assert!(matches!(s.bump_kind(), BumpKind::Minor));
        s.update(Message::Input(Input::Key(key(K::Right))));
        assert!(matches!(s.bump_kind(), BumpKind::Major));
        s.update(Message::Input(Input::Key(key(K::Left))));
        assert!(matches!(s.bump_kind(), BumpKind::Minor));
    }

    #[test]
    fn single_project_arrow_noop() {
        let mut s = State::new(node_input());
        s.update(Message::Input(Input::Key(key(K::Right))));
        assert_eq!(s.project_idx, 0);
    }

    #[test]
    fn toggles_publish_and_push() {
        let mut s = State::new(node_input());
        s.update(Message::Input(Input::Key(key(K::Down)))); // Bump
        s.update(Message::Input(Input::Key(key(K::Down)))); // Publish
        s.update(Message::Input(Input::Key(key(K::Right))));
        assert!(!s.publish);
        s.update(Message::Input(Input::Key(key(K::Down)))); // Push
        s.update(Message::Input(Input::Key(key(K::Left))));
        assert!(!s.push);
    }

    #[test]
    fn submit_builds_choice() {
        let input = ReleaseTuiInput {
            projects: vec![entry(ProjectKind::Node, ".", "1.2.3")],
            cwd_project: None,
            bump_default: 2,
            publish_default: true,
            push_default: false,
        };
        let mut s = State::new(input);
        let action = s.update(Message::Input(Input::Key(key(K::Enter))));
        assert!(matches!(action, Action::Submit));
        let c = s.choice();
        assert!(matches!(c.bump, BumpKind::Major));
        assert_eq!(c.current_version.to_string(), "1.2.3");
        assert!(c.publish);
        assert!(!c.push);
        assert_eq!(
            c.project
                .tag_for(&version::bump(&c.current_version, c.bump)),
            "v2.0.0"
        );
    }

    #[test]
    fn submit_forces_publish_off_for_non_node() {
        let input = ReleaseTuiInput {
            projects: vec![entry(ProjectKind::Android, "android", "1.0.0")],
            cwd_project: None,
            bump_default: 0,
            publish_default: true,
            push_default: true,
        };
        let s = State::new(input);
        assert!(!s.choice().publish);
    }

    #[test]
    fn esc_and_ctrl_c_quit() {
        let mut s = State::new(node_input());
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
    fn renders_form_with_preview() {
        let s = State::new(node_input());
        let mut terminal = ratatui::Terminal::new(TestBackend::new(80, 12)).unwrap();
        terminal.draw(|f| draw(f, &s)).unwrap();
        let out = buffer_to_string(terminal.backend().buffer());
        assert!(out.contains("项目"));
        assert!(out.contains("Node.js CLI · ."));
        assert!(out.contains("递增类型"));
        assert!(out.contains("0.1.0 → 0.1.1（tag: v0.1.1）"));
        assert!(out.contains("npm 发布"));
        assert!(out.contains("git 推送"));
        assert!(out.contains("enter 开始发布"));
    }

    #[test]
    fn renders_non_node_note_and_multi_project_hint() {
        let input = ReleaseTuiInput {
            projects: vec![
                entry(ProjectKind::Swift, "MacApp", "1.0.0"),
                entry(ProjectKind::Android, "android", "2.0.0"),
            ],
            cwd_project: None,
            bump_default: 0,
            publish_default: false,
            push_default: true,
        };
        let s = State::new(input);
        let mut terminal = ratatui::Terminal::new(TestBackend::new(80, 12)).unwrap();
        terminal.draw(|f| draw(f, &s)).unwrap();
        let out = buffer_to_string(terminal.backend().buffer());
        assert!(out.contains("—（非 Node 项目）"));
        assert!(out.contains("（←→ 切换）"));
        assert!(out.contains("1.0.0 → 1.0.1（tag: MacApp-v1.0.1）"));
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
