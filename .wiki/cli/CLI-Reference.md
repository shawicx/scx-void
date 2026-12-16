# CLI 命令参考

## `void project` — 项目管理

| 子命令 | 说明 |
|--------|------|
| `project init` | 交互式创建项目 |
| `project ai-rule` | 管理 AI 规则文件 |

## `void system` — 系统操作

| 子命令 | 说明 |
|--------|------|
| `system shutdown` | 关闭系统（支持 `--timer` 倒计时） |

## `void setup` — 环境安装

| 子命令 | 说明 |
|--------|------|
| `setup devenv` | 交互式搭建开发环境（按分组选择并安装） |

### `setup devenv` 详情

TTY 终端下进入两级内嵌 TUI（选分组 → 选组件，检测状态后台并行检测并实时刷新，推荐项默认勾选）；非 TTY 或 `--no-tui` 时回退问答模式。选择完成后回终端打印安装计划（依赖自动补全并标注），确认后执行，结束打印摘要与后续步骤。

**分组与组件（共 40 个，macOS；Windows 37 个）：**

| 分组 | 组件 |
|------|------|
| 基础工具 | Homebrew（macOS） |
| AI IDE | Zed（推荐）、Cursor（macOS 需手动）、VS Code、WebStorm、Claude Code、Codex CLI、IntelliJ IDEA CE、PyCharm CE、Trae、ZCode、Qoder |
| Node.js / 前端 | fnm（推荐）、Node.js LTS（推荐）、pnpm（推荐）、Bun |
| Python | uv（推荐）、Python（uv 管理，推荐）、Poetry、Ruff |
| Java | JDK（Eclipse Temurin，推荐）、Maven（推荐）、Gradle、SDKMAN!（macOS） |
| Rust | Rustup（推荐）、Rust stable（推荐） |
| 本地 AI | Ollama（推荐）、Ollama 模型（交互选择）、Hugging Face CLI |
| 镜像加速 | chsrc、npm / pnpm / Bun / PyPI / uv / Maven+Gradle / Cargo / Rustup / Homebrew 镜像、Hugging Face 镜像 |

流程：选分组 → 选组件 → 确认安装计划 → 逐个安装 → 结果摘要。

说明：

- 依赖自动补全（如只勾选 pnpm 会自动按序补装 fnm → Node.js）并在确认页标注
- 有组件失败时继续安装其余组件，依赖失败的组件跳过；有失败时进程以非零退出码结束
- 换源全部显式勾选（镜像加速分组），安装 chsrc 不再自动换源

## `void audio` — 音频转写

> 需要 `audio` feature：`cargo build --features audio`

| 子命令 | 说明 |
|--------|------|
| `audio transcribe` | 转写音频文件 |
| `audio download-model` | 下载 Whisper 模型 |
