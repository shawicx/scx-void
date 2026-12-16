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

## `void convert` — 文件格式转换

交互式检测文件格式并转换，当前支持 HEIC → PNG。

| 参数 | 缩写 | 说明 |
|------|------|------|
| `<file>` | - | 输入文件路径（缺省交互输入） |
| `--format` | `-f` | 目标格式（如 `png`） |
| `--output` | `-o` | 输出路径（默认同目录同名换后缀） |
| `--overwrite` | - | 覆盖已存在的输出文件 |

依赖：macOS 使用系统 `sips`；Linux/Windows 需 ImageMagick（`magick`）。

## `void compress` — 图片压缩为 WebP

将 JPEG/PNG/WebP 图片压缩为 WebP，支持质量预设与体积对比。

| 参数 | 缩写 | 说明 |
|------|------|------|
| `<file>` | - | 输入文件路径（缺省交互输入） |
| `--quality` | `-q` | 压缩质量 1-100（缺省交互选预设） |
| `--output` | `-o` | 输出路径（默认同目录同名换 `.webp`） |
| `--overwrite` | - | 覆盖已存在的输出文件 |

质量预设：`high (85)` / `medium (75)` / `low (60)`。依赖 `cwebp`（macOS `brew install webp`）。

## `void release` — 版本发布

自动扫描并识别子项目类型（Node CLI / Tauri / Android / Swift），更新版本号 → `git commit` → `git tag` → 推送（Node 可选 npm 发布）。子项目 tag 带目录名前缀（如 `cli-v0.1.1`），仓库根为 `v{版本}`。

| 参数 | 缩写 | 说明 |
|------|------|------|
| `--patch` / `--minor` / `--major` | - | 版本递增类型（三选一，缺省交互选择） |
| `--type` | `-t` | 项目类型 `node` / `tauri` / `android` / `swift` |
| `--path` | - | 指定子项目目录（多项目仓库） |
| `--dry-run` | - | 演练模式，不实际执行 |
| `--yes` | `-y` | 跳过发布确认 |
| `--no-push` / `--no-publish` / `--publish` | - | 推送与 npm 发布开关 |

前置条件：git 仓库、工作区干净、目标 tag 不存在。发布失败时会列出已完成步骤与手动补做命令。

## `void changelog` — 生成 / 更新 CHANGELOG

按版本 tag（semver，支持 `v` 前缀）切割提交记录，按 Conventional Commits 自动分组，生成 Keep a Changelog 风格的 `CHANGELOG.md`（最新版本在前）。

| 子命令 | 说明 |
|--------|------|
| `changelog init` | 首次全量生成（`--force` 重新生成，`--dry-run` 演练，`-o` 指定输出文件） |
| `changelog update` | 增量更新（幂等：新 tag 归档为版本段落，未发布提交并入 Unreleased） |

## `void bench` — Ollama 本地模型基准测试

交互式选择本地模型与题库，逐题测试输出对比报告，可保存 Markdown 到 `~/.scx-void/bench-reports/`。

| 用法 | 说明 |
|------|------|
| `bench` | TTY 下进入 TUI（模型多选 → 题库多选 → 运行进度与回答预览 → 结果页） |
| `bench --no-tui` | 强制问答模式（全局参数） |
| `bench --config` | 查看/初始化全局配置 `~/.scx-void/config.toml`（支持 `[[question]]` 自定义题目） |

## `void audio` — 音频转写

> 需要 `audio` feature：`cargo build --features audio`

| 子命令 | 说明 |
|--------|------|
| `audio transcribe` | 转写音频文件 |
| `audio download-model` | 下载 Whisper 模型 |
