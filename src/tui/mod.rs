//! 内嵌 TUI 基础设施。
//!
//! 设计约定（区别于已移除的全屏启动器方案）：
//! - 按命令内嵌：TUI 属于单个命令的流程，不做命令启动器；
//! - inline 视口：不进入备用屏幕，退出后最后一帧留在终端输出流中；
//! - 非TTY 降级：`Session::open` 失败时调用方回退到问答模式；
//! - 状态机/渲染均为纯逻辑，可在无终端环境下测试。

pub mod bench;
pub mod release;
pub mod setup;
pub mod widgets;

use std::io::{self, IsTerminal};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use ratatui::crossterm::event::{Event, KeyEvent, KeyEventKind};
use tokio::sync::mpsc;

/// 全局禁用开关：`--no-tui` 时交互命令回退问答模式
static TUI_DISABLED: AtomicBool = AtomicBool::new(false);

pub fn set_disabled(disabled: bool) {
    TUI_DISABLED.store(disabled, Ordering::Relaxed);
}

pub fn is_disabled() -> bool {
    TUI_DISABLED.load(Ordering::Relaxed)
}

/// TUI 运行结果
#[derive(Debug)]
pub enum TuiRunError {
    /// 终端不可用（非 TTY 或初始化失败），调用方应回退问答模式
    Unavailable,
    /// 会话内 IO 错误
    Failed(io::Error),
}

/// 会话输入事件
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    Key(KeyEvent),
    Resize,
    /// 定时刷新（无输入时触发）
    Tick,
}

/// inline TUI 会话：以 `Viewport::Inline` 嵌入终端输出流，不接管整屏。
///
/// 会话期间唯一触碰终端的类型；Drop 时停止输入泵并恢复终端状态
/// （ratatui 的 init 系列自带 panic hook，panic 时终端同样会被恢复）。
pub struct Session {
    terminal: ratatui::DefaultTerminal,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    rx: mpsc::UnboundedReceiver<Input>,
}

impl Session {
    /// 打开会话。非 TTY 或初始化失败时返回 [`TuiRunError::Unavailable`]。
    pub fn open(height: u16) -> Result<Self, TuiRunError> {
        if !io::stdout().is_terminal() {
            return Err(TuiRunError::Unavailable);
        }
        let options = ratatui::TerminalOptions {
            viewport: ratatui::Viewport::Inline(height),
        };
        let terminal =
            ratatui::try_init_with_options(options).map_err(|_| TuiRunError::Unavailable)?;
        let (tx, rx) = mpsc::unbounded_channel();
        let stop = Arc::new(AtomicBool::new(false));
        let handle = spawn_input_pump(tx, stop.clone());
        Ok(Self {
            terminal,
            stop,
            handle: Some(handle),
            rx,
        })
    }

    /// 等待下一个输入事件；超过 `tick` 无事件时返回 [`Input::Tick`]。
    pub async fn next(&mut self, tick: Duration) -> Input {
        tokio::select! {
            ev = self.rx.recv() => ev.unwrap_or(Input::Tick),
            _ = tokio::time::sleep(tick) => Input::Tick,
        }
    }

    /// 非阻塞取走一条积压输入（用于批量排空，避免逐事件重绘）
    pub fn try_input(&mut self) -> Option<Input> {
        self.rx.try_recv().ok()
    }

    /// 绘制一帧
    pub fn draw(&mut self, render: impl FnOnce(&mut ratatui::Frame)) -> io::Result<()> {
        self.terminal.draw(render).map(|_| ())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // 先停输入泵再恢复终端，避免恢复期间误读按键
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
        ratatui::restore();
    }
}

/// 输入泵：独立线程轮询 crossterm 事件并转发到通道。
///
/// crossterm 的阻塞读无法从 async 侧停止，故用 `poll` 轮询 + 停止标志，
/// 置位后 50ms 内退出。
fn spawn_input_pump(tx: mpsc::UnboundedSender<Input>, stop: Arc<AtomicBool>) -> JoinHandle<()> {
    std::thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) {
            let has_event = match ratatui::crossterm::event::poll(Duration::from_millis(50)) {
                Ok(v) => v,
                Err(_) => break,
            };
            if !has_event {
                continue;
            }
            match ratatui::crossterm::event::read() {
                // Windows 会同时上报 Press/Release，只处理按下
                Ok(Event::Key(key)) if key.kind == KeyEventKind::Press => {
                    if tx.send(Input::Key(key)).is_err() {
                        break;
                    }
                }
                Ok(Event::Resize(_, _)) => {
                    if tx.send(Input::Resize).is_err() {
                        break;
                    }
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
    })
}
