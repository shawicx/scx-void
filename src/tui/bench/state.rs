//! bench TUI 的纯状态机：消费消息、迁移状态、产出副作用请求。
//!
//! 不触碰终端与网络；副作用（启动测试/取消/保存/退出）以 [`Action`]
//! 返回给事件循环执行，便于单测。

use std::path::PathBuf;
use std::time::Instant;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::services::bench::questions::{BenchQuestion, JudgeResult};
use crate::services::bench::runner::{ModelResult, QuestionOutcome, QuestionProgress};
use crate::tui::widgets::MultiSelectState;
use crate::tui::Input;

use super::{BenchTuiInput, CategoryEntry, ModelEntry};

/// 状态机消息
#[derive(Debug)]
pub enum Message {
    Input(Input),
    Progress(QuestionProgress),
    /// 基准测试结束（Err 为意外失败的描述；取消属正常结束）
    Done(Result<Vec<ModelResult>, String>),
    /// 报告保存结果
    Saved(Result<PathBuf, String>),
}

/// 状态机副作用请求（由事件循环执行）
#[derive(Debug)]
pub enum Action {
    None,
    StartRun {
        models: Vec<String>,
        questions: Vec<BenchQuestion>,
    },
    CancelRun,
    Save,
    Quit,
}

/// 屏幕流转：模型选择 → 题库选择 → 运行 → 报告
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Models,
    Questions,
    Running,
    Report,
}

/// 当前正在评测的题目（含流式预览）
pub struct CurrentQuestion {
    pub model: String,
    pub name: String,
    /// 回答预览（超长时保留尾部）
    pub preview: String,
}

/// 运行阶段的累积状态（报告阶段复用 results）
pub struct RunState {
    pub model_names: Vec<String>,
    pub questions_total: usize,
    /// 累积结果（收到 Done 后被最终结果覆盖）
    pub results: Vec<ModelResult>,
    pub current: Option<CurrentQuestion>,
    pub started_at: Instant,
    pub cancel_requested: bool,
}

impl RunState {
    pub fn new(model_names: Vec<String>, questions_total: usize) -> Self {
        Self {
            model_names,
            questions_total,
            results: Vec::new(),
            current: None,
            started_at: Instant::now(),
            cancel_requested: false,
        }
    }

    /// 各模型已完成题数（按 model_names 顺序，未开始为 0）
    pub fn done_counts(&self) -> Vec<usize> {
        self.model_names
            .iter()
            .map(|m| {
                self.results
                    .iter()
                    .find(|r| &r.model == m)
                    .map(|r| r.outcomes.len())
                    .unwrap_or(0)
            })
            .collect()
    }

    pub fn overall_done(&self) -> usize {
        self.done_counts().iter().sum()
    }

    pub fn overall_total(&self) -> usize {
        self.model_names.len() * self.questions_total
    }
}

/// bench TUI 状态
pub struct State {
    pub host: String,
    pub models: Vec<ModelEntry>,
    pub categories: Vec<CategoryEntry>,
    pub default_categories: Vec<String>,

    pub screen: Screen,
    pub model_select: MultiSelectState,
    pub question_select: MultiSelectState,
    pub run: RunState,
    /// 报告页高亮的模型下标
    pub report_selected: usize,
    pub report_error: Option<String>,
    pub save_result: Option<Result<PathBuf, String>>,
}

impl State {
    pub fn new(input: BenchTuiInput) -> Self {
        let model_labels: Vec<String> = input.models.iter().map(|m| m.label.clone()).collect();
        let cat_items: Vec<String> = input
            .categories
            .iter()
            .map(|c| format!("{} [{}] {} 题", c.label, c.key, c.questions.len()))
            .collect();
        let cat_defaults: Vec<usize> = input
            .categories
            .iter()
            .enumerate()
            .filter(|(_, c)| input.default_categories.iter().any(|d| d == &c.key))
            .map(|(i, _)| i)
            .collect();
        Self {
            host: input.host,
            models: input.models,
            categories: input.categories,
            default_categories: input.default_categories,
            screen: Screen::Models,
            model_select: MultiSelectState::new(model_labels, &[]),
            question_select: MultiSelectState::new(cat_items, &cat_defaults),
            run: RunState::new(Vec::new(), 0),
            report_selected: 0,
            report_error: None,
            save_result: None,
        }
    }

    pub fn update(&mut self, msg: Message) -> Action {
        match msg {
            Message::Input(Input::Tick | Input::Resize) => Action::None,
            Message::Input(Input::Key(key)) => self.handle_key(&key),
            Message::Progress(progress) => {
                self.handle_progress(progress);
                Action::None
            }
            Message::Done(Ok(results)) => {
                self.run.current = None;
                self.run.results = results;
                self.screen = Screen::Report;
                self.report_selected = 0;
                Action::None
            }
            Message::Done(Err(e)) => {
                self.run.current = None;
                self.report_error = Some(e);
                self.screen = Screen::Report;
                Action::None
            }
            Message::Saved(res) => {
                self.save_result = Some(res);
                Action::None
            }
        }
    }

    fn handle_key(&mut self, key: &KeyEvent) -> Action {
        // Ctrl+C：运行中取消，其余屏幕直接退出
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return match self.screen {
                Screen::Running => {
                    self.run.cancel_requested = true;
                    Action::CancelRun
                }
                _ => Action::Quit,
            };
        }
        match self.screen {
            Screen::Models => {
                if self.model_select.handle_key(key) {
                    return Action::None;
                }
                match key.code {
                    KeyCode::Enter => {
                        if self.model_select.checked_count() == 0 {
                            return Action::None;
                        }
                        let items: Vec<String> = self
                            .categories
                            .iter()
                            .map(|c| format!("{} [{}] {} 题", c.label, c.key, c.questions.len()))
                            .collect();
                        let defaults: Vec<usize> = self
                            .categories
                            .iter()
                            .enumerate()
                            .filter(|(_, c)| self.default_categories.iter().any(|d| d == &c.key))
                            .map(|(i, _)| i)
                            .collect();
                        self.question_select = MultiSelectState::new(items, &defaults);
                        self.screen = Screen::Questions;
                        Action::None
                    }
                    KeyCode::Esc => Action::Quit,
                    _ => Action::None,
                }
            }
            Screen::Questions => {
                if self.question_select.handle_key(key) {
                    return Action::None;
                }
                match key.code {
                    KeyCode::BackTab => {
                        self.screen = Screen::Models;
                        Action::None
                    }
                    KeyCode::Enter => {
                        if self.question_select.checked_count() == 0 {
                            return Action::None;
                        }
                        let models: Vec<String> = self
                            .model_select
                            .checked_indices()
                            .iter()
                            .map(|&i| self.models[i].name.clone())
                            .collect();
                        let mut questions = Vec::new();
                        let checked = self.question_select.checked_indices();
                        for &i in &checked {
                            questions.extend(self.categories[i].questions.iter().cloned());
                        }
                        let total = questions.len();
                        self.run = RunState::new(models.clone(), total);
                        self.screen = Screen::Running;
                        Action::StartRun { models, questions }
                    }
                    KeyCode::Esc => Action::Quit,
                    _ => Action::None,
                }
            }
            Screen::Running => {
                match key.code {
                    // 运行中无文本输入，q/esc 均为停止并保留已完成结果
                    KeyCode::Char('q') | KeyCode::Esc => {
                        self.run.cancel_requested = true;
                        Action::CancelRun
                    }
                    _ => Action::None,
                }
            }
            Screen::Report => {
                match key.code {
                    KeyCode::Up => {
                        if self.report_selected > 0 {
                            self.report_selected -= 1;
                        }
                        Action::None
                    }
                    KeyCode::Down => {
                        if self.report_selected + 1 < self.run.results.len() {
                            self.report_selected += 1;
                        }
                        Action::None
                    }
                    KeyCode::Char('s') => {
                        // 已保存过不再重复触发（保存失败可重试）
                        if self.save_result.is_none() {
                            Action::Save
                        } else {
                            Action::None
                        }
                    }
                    KeyCode::Esc | KeyCode::Char('q') => Action::Quit,
                    _ => Action::None,
                }
            }
        }
    }

    fn handle_progress(&mut self, progress: QuestionProgress) {
        match progress {
            QuestionProgress::Started {
                model, question, ..
            } => {
                self.run.current = Some(CurrentQuestion {
                    model,
                    name: question.name,
                    preview: String::new(),
                });
            }
            QuestionProgress::Chunk { model, text } => {
                if let Some(cur) = &mut self.run.current {
                    if cur.model == model {
                        cur.preview.push_str(&text);
                        let n = cur.preview.chars().count();
                        if n > 800 {
                            // 超长时保留尾部（留 200 字符余量，避免逐块截断）
                            cur.preview = cur.preview.chars().skip(n - 600).collect();
                        }
                    }
                }
            }
            QuestionProgress::Finished {
                model,
                question,
                response,
                result,
                elapsed_secs,
                tokens_per_second,
                ..
            } => {
                let outcome = QuestionOutcome {
                    question,
                    response,
                    result,
                    elapsed_secs,
                    tokens_per_second,
                    prompt_tokens: None,
                    completion_tokens: None,
                };
                self.record_outcome(model, outcome);
                self.run.current = None;
            }
            QuestionProgress::Failed {
                model,
                question,
                reason,
                elapsed_secs,
                ..
            } => {
                let outcome = QuestionOutcome {
                    question,
                    response: String::new(),
                    result: JudgeResult::Unknown(reason),
                    elapsed_secs,
                    tokens_per_second: None,
                    prompt_tokens: None,
                    completion_tokens: None,
                };
                self.record_outcome(model, outcome);
                self.run.current = None;
            }
        }
    }

    fn record_outcome(&mut self, model: String, outcome: QuestionOutcome) {
        if let Some(i) = self.run.results.iter().position(|r| r.model == model) {
            self.run.results[i].outcomes.push(outcome);
        } else {
            self.run.results.push(ModelResult {
                model,
                outcomes: vec![outcome],
                interrupted: false,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::bench::questions::{MatchMode, QuestionSource};
    use ratatui::crossterm::event::KeyCode as K;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn question_fixture(category: &str) -> BenchQuestion {
        BenchQuestion {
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
        s.model_select.handle_key(&key(K::Tab));
        s.update(Message::Input(Input::Key(key(K::Enter))));
        s
    }

    /// 已全选模型并进入 Running 的状态
    fn started_fixture() -> State {
        let mut s = questions_fixture();
        s.update(Message::Input(Input::Key(key(K::Enter))));
        s
    }

    #[test]
    fn question_defaults_from_config() {
        let s = fixture();
        // math 在默认类别中 → 已勾选
        assert_eq!(s.question_select.checked_indices(), vec![0]);
    }

    #[test]
    fn enter_without_selection_stays() {
        let mut s = fixture();
        let action = s.update(Message::Input(Input::Key(key(K::Enter))));
        assert_eq!(s.screen, Screen::Models);
        assert!(matches!(action, Action::None));
    }

    #[test]
    fn esc_on_select_screens_quits() {
        let mut s = fixture();
        assert!(matches!(
            s.update(Message::Input(Input::Key(key(K::Esc)))),
            Action::Quit
        ));
    }

    #[test]
    fn start_run_assembles_models_and_questions() {
        let mut s = fixture();
        s.model_select.handle_key(&key(K::Tab)); // 全选模型
        s.update(Message::Input(Input::Key(key(K::Enter))));
        assert_eq!(s.screen, Screen::Questions);

        let action = s.update(Message::Input(Input::Key(key(K::Enter))));
        assert_eq!(s.screen, Screen::Running);
        match action {
            Action::StartRun { models, questions } => {
                assert_eq!(models, vec!["m1".to_string(), "m2".to_string()]);
                // 默认仅勾选 math
                assert_eq!(questions.len(), 1);
                assert_eq!(questions[0].category, "math");
            }
            other => panic!("预期 StartRun，实际 {:?}", other),
        }
    }

    #[test]
    fn backtab_returns_to_models() {
        let mut s = questions_fixture();
        s.update(Message::Input(Input::Key(key(K::BackTab))));
        assert_eq!(s.screen, Screen::Models);
    }

    #[test]
    fn running_state_tracks_progress() {
        let mut s = started_fixture();
        let q = question_fixture("math");
        s.update(Message::Progress(QuestionProgress::Started {
            model: "m1".to_string(),
            index: 0,
            total: 1,
            question: q.clone(),
        }));
        assert!(s.run.current.is_some());

        s.update(Message::Progress(QuestionProgress::Chunk {
            model: "m1".to_string(),
            text: "答案是 ".to_string(),
        }));
        s.update(Message::Progress(QuestionProgress::Chunk {
            model: "m1".to_string(),
            text: "42".to_string(),
        }));
        let cur = s.run.current.as_ref().unwrap();
        assert_eq!(cur.preview, "答案是 42");

        s.update(Message::Progress(QuestionProgress::Finished {
            model: "m1".to_string(),
            index: 0,
            total: 1,
            question: q,
            response: "答案是 42".to_string(),
            result: JudgeResult::Pass,
            elapsed_secs: 1.0,
            tokens_per_second: Some(10.0),
        }));
        assert!(s.run.current.is_none());
        assert_eq!(s.run.results.len(), 1);
        assert_eq!(s.run.results[0].score(), 1);
        assert_eq!(s.run.overall_done(), 1);
    }

    #[test]
    fn failed_question_records_unknown() {
        let mut s = started_fixture();
        s.update(Message::Progress(QuestionProgress::Failed {
            model: "m1".to_string(),
            index: 0,
            total: 1,
            question: question_fixture("math"),
            reason: "超时".to_string(),
            elapsed_secs: 2.0,
        }));
        assert_eq!(s.run.results.len(), 1);
        assert!(matches!(
            &s.run.results[0].outcomes[0].result,
            JudgeResult::Unknown(r) if r == "超时"
        ));
    }

    #[test]
    fn chunk_of_other_model_ignored() {
        let mut s = started_fixture();
        s.update(Message::Progress(QuestionProgress::Started {
            model: "m1".to_string(),
            index: 0,
            total: 1,
            question: question_fixture("math"),
        }));
        s.update(Message::Progress(QuestionProgress::Chunk {
            model: "m2".to_string(),
            text: "不应出现".to_string(),
        }));
        assert!(s.run.current.as_ref().unwrap().preview.is_empty());
    }

    #[test]
    fn running_quit_keys_cancel() {
        let mut s = started_fixture();
        assert!(matches!(
            s.update(Message::Input(Input::Key(key(K::Char('q'))))),
            Action::CancelRun
        ));
        assert!(s.run.cancel_requested);
        assert!(matches!(
            s.update(Message::Input(Input::Key(key(K::Esc)))),
            Action::CancelRun
        ));
    }

    #[test]
    fn ctrl_c_cancels_when_running_quits_otherwise() {
        let mut s = started_fixture();
        let ctrl_c = KeyEvent::new(K::Char('c'), KeyModifiers::CONTROL);
        assert!(matches!(
            s.update(Message::Input(Input::Key(ctrl_c.clone()))),
            Action::CancelRun
        ));

        let mut s2 = fixture();
        assert!(matches!(
            s2.update(Message::Input(Input::Key(ctrl_c))),
            Action::Quit
        ));
    }

    #[test]
    fn done_transitions_to_report() {
        let mut s = started_fixture();
        let action = s.update(Message::Done(Ok(vec![ModelResult {
            model: "m1".to_string(),
            outcomes: vec![],
            interrupted: false,
        }])));
        assert!(matches!(action, Action::None));
        assert_eq!(s.screen, Screen::Report);
    }

    #[test]
    fn report_keys_select_save_quit() {
        let mut s = started_fixture();
        s.update(Message::Done(Ok(vec![
            ModelResult {
                model: "m1".to_string(),
                outcomes: vec![],
                interrupted: false,
            },
            ModelResult {
                model: "m2".to_string(),
                outcomes: vec![],
                interrupted: false,
            },
        ])));

        s.update(Message::Input(Input::Key(key(K::Down))));
        assert_eq!(s.report_selected, 1);
        s.update(Message::Input(Input::Key(key(K::Down))));
        assert_eq!(s.report_selected, 1); // 夹紧
        s.update(Message::Input(Input::Key(key(K::Up))));
        assert_eq!(s.report_selected, 0);

        assert!(matches!(
            s.update(Message::Input(Input::Key(key(K::Char('s'))))),
            Action::Save
        ));
        s.update(Message::Saved(Ok(PathBuf::from("/tmp/report.md"))));
        // 已保存后再按 s 不重复触发
        assert!(matches!(
            s.update(Message::Input(Input::Key(key(K::Char('s'))))),
            Action::None
        ));
        assert!(matches!(
            s.update(Message::Input(Input::Key(key(K::Esc)))),
            Action::Quit
        ));
    }

    #[test]
    fn done_error_shows_in_report() {
        let mut s = started_fixture();
        s.update(Message::Done(Err("意外失败".to_string())));
        assert_eq!(s.screen, Screen::Report);
        assert_eq!(s.report_error.as_deref(), Some("意外失败"));
    }
}
