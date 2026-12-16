# 架构概览

scx-void 是一款面向开发者的多功能 Rust CLI 工具，提供项目初始化、开发环境安装、AI 规则管理、图像转换与压缩、版本发布、CHANGELOG 生成、Ollama 本地基准测试、音频转写（feature 门控）和系统操作等能力。

## 架构分层

项目采用**分层架构**，职责清晰分离：

```
┌─────────────────────────────────────────────────────────┐
│  CLI 层 (src/cli/)                                      │
│  解析命令行参数，处理用户交互，分发到 Services 层          │
├─────────────────────────────────────────────────────────┤
│  TUI 层 (src/tui/)                                      │
│  内嵌 ratatui TUI（inline 视口）：纯状态机 + 渲染，       │
│  副作用由事件循环执行；非 TTY 回退问答模式                 │
├─────────────────────────────────────────────────────────┤
│  Services 层 (src/services/)                            │
│  核心业务逻辑：项目、开发环境、发布、基准测试等            │
├─────────────────────────────────────────────────────────┤
│  Platform / Utils 层 (src/platform/, src/utils/)        │
│  平台抽象和工具函数：文件系统、GitHub URL 解析、Shell 操作 │
└─────────────────────────────────────────────────────────┘
```

### 层间依赖规则

- **CLI 层** → 调用 Services 层与 TUI 层，不直接操作 Platform/Utils
- **TUI 层** → 纯状态机（消息进、动作出），副作用交回 CLI/Services 执行
- **Services 层** → 调用 Platform/Utils 完成底层操作，不依赖 CLI/TUI
- **Platform/Utils 层** → 独立的底层能力，无上层依赖

## 模块结构

```
src/
├── main.rs                  # 入口：CLI 定义和分发（全局 --no-tui）
├── errors.rs                # 集中化错误类型定义
├── cli/                     # CLI 层
│   ├── mod.rs               # 命令导出与入口函数
│   ├── project.rs           # project 命令（init / ai-rule）
│   ├── system.rs            # system 命令（shutdown）
│   ├── setup.rs             # setup 命令（devenv：分组选择 → 计划确认 → 安装）
│   ├── bench.rs             # bench 命令（Ollama 基准测试交互流程）
│   ├── release.rs           # release 命令（多项目版本发布）
│   ├── changelog.rs         # changelog 命令（init / update）
│   ├── convert.rs           # convert 命令（图像格式转换）
│   ├── compress.rs          # compress 命令（图片压缩为 WebP）
│   ├── audio.rs             # audio 命令（transcribe / download-model，feature 门控）
│   └── utils.rs             # CLI 层共享工具
├── services/                # Services 层
│   ├── project/             # 项目管理（init / ai-rule / GitHub 模板系统）
│   ├── setup/               # 开发环境安装（分组注册表 / 安装计划 / detect 辅助）
│   ├── bench/               # Ollama 基准测试（client / 题库 / runner / 报告 / 配置）
│   ├── release/             # 版本发布（node / tauri / android / swift 探测与流程）
│   ├── changelog/           # CHANGELOG 生成（git 提交解析 / 渲染）
│   ├── compress/            # 图片压缩为 WebP
│   ├── convert/             # 图像格式转换（HEIC 等）
│   ├── audio/               # 音频转写（Whisper，feature 门控）
│   └── system/              # 系统操作（关机）
├── tui/                     # 内嵌 TUI（ratatui inline 视口，非 TTY 降级）
│   ├── mod.rs               # Session / 输入泵 / 全局禁用开关（--no-tui）
│   ├── widgets.rs           # 可复用组件（可过滤多选列表）
│   ├── setup.rs             # setup 两级选择（分组 → 组件）状态机
│   ├── bench/               # bench 多屏状态机与渲染
│   └── release.rs           # release 确认页状态机
├── platform/                # 平台抽象层
│   ├── mod.rs               # SystemOps trait 定义
│   ├── macos.rs             # macOS 实现
│   └── windows.rs           # Windows 实现
└── utils/                   # 工具函数层
    ├── fs.rs                # 文件系统操作
    ├── git.rs               # GitHub URL 解析与归档 URL 构建
    └── shell.rs             # Shell 工具（预留）
```

## 核心设计模式

### 1. Trait 抽象（平台无关性）

`SystemOps` trait 定义平台特定接口，编译时选择具体实现：

- 关联代码：`src/platform/mod.rs`

```rust
pub trait SystemOps {
    fn shutdown_in(&self, seconds: u64) -> duct::Expression;
}
```

→ 详见 [平台抽象层](../platform/Platform-Abstraction.md)

### 2. 安装器注册表（声明式组件）

`setup devenv` 的 40 个组件按分组注册，`Installer` trait 声明 ID / 分组 / 依赖 / 各平台安装步骤；安装顺序由依赖闭包 + 拓扑排序计算：

- 关联代码：`src/services/setup/{installer,plan,mod}.rs`

→ 详见 [环境安装服务](../services/setup/Setup-Service.md)

### 3. GitHub 归档下载

模板项目通过 GitHub codeload API 下载 zip 归档并解压，无需安装 git：

- 关联代码：`src/services/project/git/archive.rs`

```
下载流程: parse_github_url → build_archive_url → reqwest 下载 → zip 解压 → copy_dir_all
```

### 4. 内嵌 TUI 约定

按命令内嵌（不做全屏启动器）：inline 视口不进备用屏幕；状态机/渲染为纯逻辑可单测；安装类子进程继承 stdio 回终端执行；非 TTY 或 `--no-tui` 时回退问答模式。

- 关联代码：`src/tui/mod.rs`（设计约定见模块文档注释）

### 5. Feature Flag

音频功能通过 Cargo feature gate 控制：

- 关联代码：`Cargo.toml`

```toml
[features]
default = []
audio = ["whisper-rs", "symphonia"]
```

### 6. 集中化错误处理

所有错误变体统一定义在 `src/errors.rs`，使用 `thiserror` 派生 `Display` 和 `Error` trait。

→ 详见 [错误处理](Error-Handling.md)

## 外部依赖关系

| 依赖 | 用途 | 是否可选 |
|------|------|----------|
| clap | CLI 参数解析 | 必选 |
| dialoguer | 交互式提示 | 必选 |
| duct | Shell 命令执行 | 必选 |
| tokio | 异步运行时 | 必选 |
| ratatui | 内嵌 TUI（inline 视口） | 必选 |
| reqwest | HTTP 请求（模板下载、Ollama API、二进制下载） | 必选 |
| indicatif | 进度条 | 必选 |
| zip | zip 归档解压 | 必选 |
| semver / serde / serde_json / toml / toml_edit / regex | 版本号、配置与清单解析 | 必选 |
| tokio-util / futures-util / tempfile / url / dirs / thiserror | 异步 IO、临时目录、路径与错误派生 | 必选 |
| symphonia | 音频解码 | 可选（audio feature） |
| whisper-rs | Whisper 语音转文字 | 可选（audio feature） |

## 相关文档

- [错误处理](Error-Handling.md)
- [开发指南](Development-Guide.md)
- [CLI 命令参考](../cli/CLI-Reference.md)
- [项目服务](../services/project/Project-Service.md)
- [环境安装服务](../services/setup/Setup-Service.md)
- [音频服务](../services/audio/Audio-Service.md)
- [系统服务](../services/system/System-Service.md)
- [平台抽象层](../platform/Platform-Abstraction.md)
- [工具函数](../utils/Utilities.md)

---

> 最后更新：2026-12-16
