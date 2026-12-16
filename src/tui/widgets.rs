//! 可复用的 TUI 组件。

use std::collections::HashSet;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, ListItem, ListState};
use ratatui::Frame;

/// 可过滤的多选列表状态（纯数据，由各命令的状态机持有）。
///
/// 按键约定：输入字符即过滤、退格清除、↑↓ 移动光标、space 切换选中、
/// tab 全选/取消全选可见项；enter / esc 等屏幕级按键不消费，交回状态机。
#[derive(Debug)]
pub struct MultiSelectState {
    items: Vec<String>,
    checked: HashSet<usize>,
    filter: String,
    /// 光标在过滤后可见列表中的位置
    cursor: usize,
}

impl MultiSelectState {
    pub fn new(items: Vec<String>, defaults: &[usize]) -> Self {
        Self {
            items,
            checked: defaults.iter().copied().collect(),
            filter: String::new(),
            cursor: 0,
        }
    }

    pub fn filter(&self) -> &str {
        &self.filter
    }

    pub fn total(&self) -> usize {
        self.items.len()
    }

    pub fn checked_count(&self) -> usize {
        self.checked.len()
    }

    pub fn is_checked(&self, idx: usize) -> bool {
        self.checked.contains(&idx)
    }

    pub fn label(&self, idx: usize) -> &str {
        &self.items[idx]
    }

    /// 选中的原始索引（升序；过滤不影响已选集合）
    pub fn checked_indices(&self) -> Vec<usize> {
        let mut v: Vec<usize> = self.checked.iter().copied().collect();
        v.sort_unstable();
        v
    }

    /// 过滤命中的原始索引（保持原顺序）
    pub fn visible(&self) -> Vec<usize> {
        let f = self.filter.to_lowercase();
        self.items
            .iter()
            .enumerate()
            .filter(|(_, s)| f.is_empty() || s.to_lowercase().contains(&f))
            .map(|(i, _)| i)
            .collect()
    }

    /// 处理按键；返回 true 表示已消费
    pub fn handle_key(&mut self, key: &KeyEvent) -> bool {
        match key.code {
            // space 优先于通用字符分支（空格用于切换选中，不进入过滤）
            KeyCode::Char(' ')
                if !key.modifiers.intersects(
                    KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER,
                ) =>
            {
                let visible = self.visible();
                if let Some(&idx) = visible.get(self.cursor) {
                    if !self.checked.insert(idx) {
                        self.checked.remove(&idx);
                    }
                }
                true
            }
            KeyCode::Char(c)
                if !key.modifiers.intersects(
                    KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER,
                ) =>
            {
                self.filter.push(c);
                self.clamp_cursor();
                true
            }
            KeyCode::Backspace => {
                self.filter.pop();
                self.clamp_cursor();
                true
            }
            KeyCode::Up => {
                if self.cursor > 0 {
                    self.cursor -= 1;
                }
                true
            }
            KeyCode::Down => {
                if self.cursor + 1 < self.visible().len() {
                    self.cursor += 1;
                }
                true
            }
            KeyCode::Tab => {
                let visible = self.visible();
                let all_checked =
                    !visible.is_empty() && visible.iter().all(|i| self.checked.contains(i));
                for i in visible {
                    if all_checked {
                        self.checked.remove(&i);
                    } else {
                        self.checked.insert(i);
                    }
                }
                true
            }
            _ => false,
        }
    }

    /// 过滤变化后夹紧光标
    fn clamp_cursor(&mut self) {
        let n = self.visible().len();
        if n == 0 {
            self.cursor = 0;
        } else if self.cursor >= n {
            self.cursor = n - 1;
        }
    }
}

/// 渲染多选列表：标题（含已选数）+ 过滤行 + 列表 + 快捷键提示。
///
/// `suffix` 为列表项后缀（如实时检测状态），不参与过滤匹配
pub fn render_multiselect(
    f: &mut Frame,
    area: Rect,
    title: &str,
    state: &MultiSelectState,
    hints: &str,
    suffix: &dyn Fn(usize) -> String,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(area);

    let title_line = Line::from(vec![
        Span::from(format!("{} ", title)).bold(),
        Span::from(format!("已选 {}/{}", state.checked_count(), state.total())).dark_gray(),
    ]);
    f.render_widget(title_line, chunks[0]);

    let filter_line = if state.filter().is_empty() {
        Line::from(Span::from("过滤: （直接输入过滤）").dark_gray())
    } else {
        Line::from(Span::from(format!("过滤: {}▏", state.filter)))
    };
    f.render_widget(filter_line, chunks[1]);

    let visible = state.visible();
    let items: Vec<ListItem> = visible
        .iter()
        .map(|&idx| {
            let base = if state.is_checked(idx) {
                Span::from(format!("[✓] {}", state.label(idx))).green()
            } else {
                Span::from(format!("[ ] {}", state.label(idx)))
            };
            let line = Line::from(vec![base, Span::from(suffix(idx)).dark_gray()]);
            ListItem::new(line)
        })
        .collect();
    let mut list_state = ListState::default();
    if !visible.is_empty() {
        list_state.select(Some(state.cursor.min(visible.len() - 1)));
    }
    let list = List::new(items)
        .highlight_symbol("❯ ")
        .highlight_style(Style::default().bg(Color::DarkGray));
    f.render_stateful_widget(list, chunks[2], &mut list_state);

    f.render_widget(Line::from(Span::from(hints).dark_gray()), chunks[3]);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn state() -> MultiSelectState {
        MultiSelectState::new(
            vec!["alpha".to_string(), "beta".to_string(), "gamma".to_string()],
            &[1],
        )
    }

    #[test]
    fn defaults_checked() {
        let s = state();
        assert_eq!(s.checked_indices(), vec![1]);
        assert_eq!(s.checked_count(), 1);
    }

    #[test]
    fn space_toggles_cursor_item() {
        let mut s = state();
        assert!(s.handle_key(&key(KeyCode::Char(' ')))); // 光标在 alpha
        assert_eq!(s.checked_indices(), vec![0, 1]);
        assert!(s.handle_key(&key(KeyCode::Char(' '))));
        assert_eq!(s.checked_indices(), vec![1]);
    }

    #[test]
    fn filter_narrows_and_cursor_clamps() {
        let mut s = state();
        s.handle_key(&key(KeyCode::Down)); // cursor 1
        s.handle_key(&key(KeyCode::Down)); // cursor 2
        assert!(s.handle_key(&key(KeyCode::Char('b')))); // 过滤后仅剩 beta
        assert_eq!(s.visible(), vec![1]);
        assert!(s.handle_key(&key(KeyCode::Char(' ')))); // 切换 beta（原已选 → 取消）
        assert!(s.checked_indices().is_empty());
        assert!(s.handle_key(&key(KeyCode::Backspace)));
        assert_eq!(s.visible().len(), 3);
    }

    #[test]
    fn filter_keeps_checked_set() {
        let mut s = state();
        assert!(s.handle_key(&key(KeyCode::Char('g')))); // 仅剩 gamma
        assert!(s.handle_key(&key(KeyCode::Char(' '))));
        assert_eq!(s.checked_indices(), vec![1, 2]); // 过滤不影响已选集合
    }

    #[test]
    fn tab_toggles_all_visible() {
        let mut s = state();
        assert!(s.handle_key(&key(KeyCode::Tab)));
        assert_eq!(s.checked_indices(), vec![0, 1, 2]);
        assert!(s.handle_key(&key(KeyCode::Tab)));
        assert!(s.checked_indices().is_empty());
    }

    #[test]
    fn screen_keys_not_consumed() {
        let mut s = state();
        assert!(!s.handle_key(&key(KeyCode::Enter)));
        assert!(!s.handle_key(&key(KeyCode::Esc)));
        assert!(!s.handle_key(&key(KeyCode::BackTab)));
    }

    #[test]
    fn ctrl_char_not_consumed_as_filter() {
        let mut s = state();
        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert!(!s.handle_key(&ctrl_c));
        assert!(s.filter().is_empty());
    }
}
