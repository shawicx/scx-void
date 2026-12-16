# scx-void

一款面向开发者的 Rust CLI 工具，提供项目初始化、开发环境搭建、AI 规则管理、系统操作等能力。

## 安装

```bash
# 基础安装
cargo install --path .

# 启用音频转录功能
cargo install --path . --features audio
```

或直接运行：

```bash
cargo run -- <command>
```

## 命令

### `project init` — 初始化项目

从模板或自定义 GitHub 仓库创建新项目。

```bash
# 交互式选择模板
scx-void project init

# 使用指定模板
scx-void project init -t vue3-standard

# 使用自定义仓库
scx-void project init -u owner/repo -n my-project

# 指定分支或标签
scx-void project init -t node-ts-cli -b v1.0
```

**参数：**

| 参数 | 缩写 | 说明 |
|------|------|------|
| `--template` | `-t` | 模板 ID（见下方模板列表） |
| `--url` | `-u` | 自定义 GitHub 仓库（格式：`owner/repo`） |
| `--branch` | `-b` | Git 分支或标签 |
| `--name` | `-n` | 项目名称 |

**可用模板：**

| ID | 名称 | 技术栈 |
|----|------|--------|
| `node-ts-cli` | Node TypeScript CLI | CLI 工具模板 |
| `vue3-standard` | Vue 3 Standard | Vue 3 + TypeScript + Vite |
| `react-modern` | React Modern | React 18 + TypeScript + Vite |
| `nestjs-rest` | NestJS REST API | NestJS RESTful API |
| `nextjs-app` | NextJS App Router | NextJS 14 + App Router + TypeScript |

### `project ai-rule` — 管理AI编码规则

按技术栈生成 AI 代码规则文件（AGENTS.md），内容包含通用规则 + 该技术栈的目录结构、包管理器、构建命令、依赖管理最佳实践。

```bash
# 交互式选择技术栈
scx-void project ai-rule

# 直接指定技术栈
scx-void project ai-rule -t vue3
scx-void project ai-rule -t react
scx-void project ai-rule -t tauri

# 强制覆盖已有文件（自动备份为 AGENTS.md.backup）
scx-void project ai-rule -t vue3 -f
```

**参数：**

| 参数 | 缩写 | 说明 |
|------|------|------|
| `--type` | `-t` | 技术栈 ID（见下表，缺省时交互式选择） |
| `--force` | `-f` | 强制覆盖已有文件，原文件备份为 `.backup` |

**支持的技术栈：**

| ID | 名称 | 适用场景 |
|----|------|---------|
| `vue3` | Vue 3 | Vue 3 + TypeScript + Vite |
| `react` | React | React 18 + TypeScript + Vite |
| `nextjs` | NextJS | NextJS 14 + App Router |
| `node-cli` | Node CLI | Node.js + TypeScript CLI（ESM） |
| `nestjs` | NestJS | NestJS RESTful API |
| `tauri` | Tauri | Rust + 前端桌面应用 |
| `java` | Java | Maven / Gradle / Spring |
| `rust` | Rust | Rust (Cargo) |
| `python` | Python | uv / poetry / pip |
| `go-cli` | Go CLI | Go 语言 CLI（Go Modules + cobra/urfave-cli） |
| `gpui` | GPUI | GPUI 桌面应用（Rust + GPU UI，含 gpui-kit 组件库约定） |

> 前端相关栈（vue3 / react / nextjs / node-cli / nestjs）统一要求 `pnpm` + Node 22+。
>
> `project init` 创建新项目时，会按所选模板自动生成对应的 AGENTS.md。

### `setup devenv` — 搭建开发环境

交互式选择并安装开发环境组件，按分组管理。TTY 终端下进入两级内嵌 TUI（选分组 → 选组件，检测状态在后台并行检测并实时刷新，推荐项默认勾选）；非 TTY 或 `--no-tui` 时回退问答模式。选择完成后回终端打印安装计划（依赖自动补全并标注），确认后执行，安装日志直接输出，结束打印摘要与后续步骤。

```bash
scx-void setup devenv
```

**分组与组件（共 40 个，macOS；Windows 37 个）：**

| 分组 | 组件 |
|------|------|
| 基础工具 | Homebrew（macOS） |
| AI IDE | Zed（推荐）、Cursor（macOS 需手动）、VS Code、WebStorm、Claude Code、Codex CLI、IntelliJ IDEA CE、PyCharm CE、Trae、ZCode、Qoder |
| Node.js / 前端 | fnm（推荐）、Node.js LTS（推荐）、pnpm（推荐）、Bun |
| Python | uv（推荐）、Python（uv 管理，推荐）、Poetry、Ruff |
| Java | JDK（Eclipse Temurin，跟随最新 GA）、Maven（推荐）、Gradle、SDKMAN!（macOS） |
| Rust | Rustup（推荐）、Rust stable（推荐） |
| 本地 AI | Ollama（推荐）、Ollama 模型（交互选择）、Hugging Face CLI |
| 镜像加速 | chsrc、npm / pnpm / Bun / PyPI / uv / Maven+Gradle / Cargo / Rustup / Homebrew 镜像、Hugging Face 镜像 |

**说明：**

- **依赖自动补全**：如只勾选 pnpm，会自动按序补装 fnm → Node.js，并在确认页标注
- **手动安装项**（如 macOS 上的 Cursor、Windows 上的 Maven / Gradle）只提示官网地址，不计入安装结果
- **换源全部显式勾选**（镜像加速分组）；Hugging Face 镜像通过 `HF_ENDPOINT=https://hf-mirror.com` 生效；Ollama 官方无镜像机制
- 某组件安装失败时继续安装其余组件，依赖失败的组件跳过并说明；**有失败时进程以非零退出码结束**
- 安装后提示重开终端使 PATH 与环境变量生效；安装了 Ollama 模型后可运行 `scx-void bench` 做本地基准测试

### `system shutdown` — 系统关机

```bash
# 立即关机
scx-void system shutdown

# 定时关机（60秒后）
scx-void system shutdown -t 60
```

**参数：**

| 参数 | 缩写 | 说明 |
|------|------|------|
| `--timer` | `-t` | 延迟秒数（默认：0） |

### `convert` — 转换文件格式

交互式检测文件格式并转换，当前支持 HEIC → PNG。

```bash
# 交互式：输入路径并选择目标格式
scx-void convert

# 直接转换
scx-void convert photo.heic -f png

# 指定输出路径
scx-void convert photo.heic -f png -o /tmp/photo.png

# 覆盖已存在的输出文件
scx-void convert photo.heic -f png --overwrite
```

**参数：**

| 参数 | 缩写 | 说明 |
|------|------|------|
| `<file>` | - | 输入文件路径（可选，缺省交互输入） |
| `--format` | `-f` | 目标格式（如 `png`，可选） |
| `--output` | `-o` | 输出路径（可选，默认同目录同名换后缀） |
| `--overwrite` | - | 覆盖已存在的输出文件 |

**依赖：** macOS 使用系统自带 `sips`；Linux/Windows 需安装 ImageMagick（`magick` 命令）。

### `compress` — 图片压缩为 WebP

将 JPEG/PNG/WebP 图片压缩为 WebP 格式，支持质量预设与体积对比。

```bash
# 交互式：输入路径并选择质量档位
scx-void compress

# 直接指定质量压缩
scx-void compress photo.jpg -q 75

# 指定输出路径
scx-void compress photo.png -q 85 -o /tmp/photo.webp

# 覆盖已存在的输出文件
scx-void compress photo.jpg -q 75 --overwrite
```

**参数：**

| 参数 | 缩写 | 说明 |
|------|------|------|
| `<file>` | - | 输入文件路径（可选，缺省交互输入） |
| `--quality` | `-q` | 压缩质量 1-100（可选，缺省交互选 high/medium/low） |
| `--output` | `-o` | 输出路径（可选，默认同目录同名换 `.webp`） |
| `--overwrite` | - | 覆盖已存在的输出文件 |

**质量预设：** `high (85)` / `medium (75)` / `low (60)`，交互式选择时展示。

**依赖：** 需安装 libwebp（提供 `cwebp` 命令）：macOS `brew install webp`，Linux `sudo apt install webp`，Windows `winget install Google.WebP`。

### `release` — 版本发布

支持**多项目（monorepo）仓库**：自动扫描仓库根目录与子目录，识别全部可发布项目。交互模式下检测到多个项目时列出全部候选供选择（当前目录所在项目默认高亮）；仅一个项目时自动选中；`--yes` / `--dry-run` 非交互时自动选中当前目录所在项目，无法确定时报错并提示 `--path`。

- **Node.js CLI 项目**：更新 `package.json` 版本 → `git commit` → `git tag` → 推送 → `npm publish`
- **Tauri V2 项目**：同步更新 `package.json` / `src-tauri/tauri.conf.json` / `src-tauri/Cargo.toml` → `git commit` → `git tag` → 推送
- **Android（Kotlin）项目**：更新应用模块 `build.gradle(.kts)` 的 `versionName`（`versionCode` 自增）→ `git commit` → `git tag` → 推送
- **macOS（Swift）项目**：更新 `*.xcodeproj/project.pbxproj` 的 `MARKETING_VERSION`（`CURRENT_PROJECT_VERSION` 自增）→ `git commit` → `git tag` → 推送

> Android / Swift 只做版本号与 tag，构建产物（AAB / App Store 包）由 CI 按 tag 触发构建。

**多项目规则：**

- 扫描深度为仓库根下 3 层子目录，跳过 `node_modules` / `build` / 隐藏目录等，以及 `tests` / `fixtures` / `examples` / `docs` 等测试示例目录
- pnpm / npm workspaces 根（`pnpm-workspace.yaml`、`workspaces` 字段等）在存在其他子项目时不作为发布项目；仓库内只有根包时（单包仓库配 pnpm-workspace.yaml）仍以根包为准
- 仓库根项目的 tag 保持 `v{版本}`；子项目 tag 带目录名前缀，如 `packages/cli` → `cli-v0.1.1`、`android` → `android-v1.2.0`（互不冲突，也不影响 `changelog` 命令按 `v*` 解析）

```bash
# 交互模式（TTY）进入单屏 TUI 确认页：项目切换、递增类型（实时预览版本与 tag）、npm 发布与推送开关，回车后回终端执行发布
scx-void release

# --yes / --dry-run 等非交互参数不进入 TUI，行为同前

# 在子项目目录内执行：唯一项目或 --yes 时自动选中该项目
cd packages/cli && scx-void release --patch

# 多项目仓库中按目录或类型指定
scx-void release --path packages/cli --patch
scx-void release --type android --patch

# 演练模式：只打印将执行的步骤，不修改任何文件
scx-void release --patch --dry-run

# 跳过推送 / 跳过 npm 发布
scx-void release --patch --no-push
scx-void release --patch --no-publish
```

**参数：**

| 参数 | 缩写 | 说明 |
|------|------|------|
| `--patch` / `--minor` / `--major` | - | 版本递增类型（三选一，缺省交互选择） |
| `--type` | `-t` | 项目类型 `node` / `tauri` / `android` / `swift`（支持别名 `kotlin`、`macos`） |
| `--path` | - | 指定项目目录（多项目仓库；相对当前目录或仓库根） |
| `--dry-run` | - | 演练模式，不实际执行 |
| `--yes` | `-y` | 跳过发布确认（npm 发布询问也按默认"发布"处理） |
| `--no-push` | - | 跳过 git push |
| `--publish` | - | 发布到 npm（与 `--no-publish` 互斥） |
| `--no-publish` | - | 跳过 npm publish（发布由 GitHub CI 完成的项目用） |

> Node 项目未指定 `--publish` / `--no-publish` 时会交互询问"是否发布到 npm"；其余项目类型不涉及 npm 发布。多个项目且无法交互（`--yes` / `--dry-run`）时会列出候选并提示用 `--path` 指定。

**前置条件：** git 仓库、工作区干净、目标 tag 不存在；本地执行 npm publish 时要求非 `private` 且已安装 npm（走 CI 发布的 `--no-publish` 项目不受此限制）。发布失败时会列出已完成步骤与手动补做命令，不会自动回滚。

> Tauri 项目中 `tauri.conf.json` 的 `version` 若为 `"../package.json"` 引用形式则自动跳过（以 `package.json` 为版本源）；`src-tauri/Cargo.lock` 不会更新，下次构建时自动同步。Android 项目需 `settings.gradle(.kts)` 且某模块声明 `com.android.application` 插件，`versionName` 为字面量（不支持变量引用）。

### `changelog` — 生成 / 更新 CHANGELOG

按版本 tag（semver，支持 `v` 前缀）切割 git 提交记录，生成 Keep a Changelog 风格的 `CHANGELOG.md`，**最新版本在前**。提交按 Conventional Commits 规范自动分组（`feat` → Features、`fix` → Bug Fixes 等），无法识别的提交归入 Other Changes；`!` 或 `BREAKING CHANGE` 标记的提交会前置到 ⚠ BREAKING CHANGES。

```bash
# 首次生成：遍历所有 tag，输出完整 CHANGELOG.md
scx-void changelog init

# 已存在时重新生成
scx-void changelog init --force

# 增量更新：新发布的 tag 归档为版本段落，未发布提交合并进 Unreleased（幂等，可重复执行）
scx-void changelog update

# 演练模式：打印将生成的内容，不实际写入
scx-void changelog init --dry-run
scx-void changelog update --dry-run

# 指定输出文件
scx-void changelog init -o docs/CHANGELOG.md
```

| 子命令 | 参数 | 缩写 | 说明 |
|---|---|---|---|
| `init` | `--file` | `-o` | 输出文件路径（默认 `CHANGELOG.md`） |
| `init` | `--force` | `-f` | 已存在时强制重新生成 |
| `init` / `update` | `--dry-run` | - | 演练模式，不实际写入 |
| `update` | `--file` | `-o` | 输出文件路径（默认 `CHANGELOG.md`） |

**说明：** `update` 幂等——无新提交 / 新 tag 时不会修改文件；Unreleased 中已有条目按短哈希去重，手工编写的条目会原样保留。解析不出 semver 的 tag（如 `nightly`）不参与版本分割。文件不存在时 `update` 等价于 `init`。

### `bench` — Ollama 本地模型基准测试

交互式选择模型与题库，逐题测试后输出对比报告，可保存 Markdown 到 `~/.scx-void/bench-reports/`。

```bash
scx-void bench           # TTY 终端进入 TUI 界面（带过滤的多选、运行实时进度与回答预览、结果页）
scx-void --no-tui bench  # 强制问答模式（非 TTY 环境自动回退问答）
scx-void bench --config  # 查看/初始化全局配置文件（~/.scx-void/config.toml）
```

- TUI 快捷键：`space` 选中/取消、`tab` 全选可见、输入即过滤、`enter` 确认；运行中 `q` 停止并保留已完成结果；结果页 `↑↓` 切换模型、`s` 保存报告、`esc` 退出
- 题库默认勾选配置中的类别，`[[question]]` 自定义题目会作为「自定义题目」类别出现

### `audio` — 音频转录（需启用 audio feature）

```bash
# 需要启用 audio feature
cargo run --features audio -- audio <subcommand>
```

## 开发

```bash
cargo build                        # 调试构建
cargo build --features audio       # 启用音频功能
cargo build --release              # 发布构建

cargo test                         # 运行所有测试
cargo clippy -- -D warnings        # 代码检查
cargo fmt --check                  # 检查格式
```

## 许可证

MIT
