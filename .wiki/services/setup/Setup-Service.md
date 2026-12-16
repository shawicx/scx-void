# 环境安装服务 (Setup Service)

对应 `src/services/setup/` — 开发环境一键安装（`setup devenv`）

## 架构

```
SetupService (分组注册表 + 编排器)
  ├── Installer trait (统一接口,Send + Sync 可跨线程共享)
  │   ├── base/homebrew.rs        Homebrew (macOS)
  │   ├── ai_ide/                 Zed / Cursor / VS Code / WebStorm / Claude Code / Codex /
  │   │                           IntelliJ IDEA CE / PyCharm CE / Trae / ZCode / Qoder
  │   ├── node/                   fnm / Node.js / pnpm / Bun
  │   ├── python/                 uv / Python / Poetry / Ruff
  │   ├── java/                   JDK / Maven / Gradle / SDKMAN! (macOS)
  │   ├── rust/                   Rustup / Rust stable
  │   ├── local_ai/               Ollama / Ollama 模型 / Hugging Face CLI
  │   └── mirror/                 chsrc + 10 项换源 (npm/pnpm/bun/PyPI/uv/Java/Cargo/Rustup/Brew/HF)
  ├── detect.rs   (检测辅助:命令版本 / 绝对路径定位 / Info.plist / 配置片段)
  └── plan.rs     (安装计划:依赖闭包 + Kahn 拓扑排序,纯函数)
```

CLI 层 (`src/cli/setup.rs`) 负责交互(TUI / 问答降级)、安装计划确认页与摘要;TUI 状态机在 `src/tui/setup.rs`(两级多选,检测在后台线程并行)。

## Installer Trait

```rust
pub trait Installer: Send + Sync {
    fn id(&self) -> &'static str;                 // 稳定 ID(依赖声明用,kebab-case)
    fn name(&self) -> &str;                       // 中文展示名
    fn description(&self) -> &str { "" }          // 一句话说明
    fn group(&self) -> Group;                     // 所属分组
    fn depends_on(&self) -> &'static [&'static str] { &[] }  // 依赖的组件 ID
    fn recommended(&self) -> bool { false }       // 新机推荐(TUI 预勾选)
    fn steps(&self) -> InstallSteps;              // 各平台声明式安装步骤
    fn is_installed(&self) -> Option<String>;     // 检测安装状态
    fn install(&self) -> Result<(), ScxVoidError> // 默认执行 current() 步骤,多步安装器覆写
}
```

```rust
pub enum Group { Base, AiIde, Node, Python, Java, Rust, LocalAi, Mirror }
// ALL_GROUPS 顺序即 TUI 展示顺序;注册表中同分组组件连续排列

pub enum InstallStep {
    Brew { cask, name },          // brew install [--cask] name(经 resolve_brew 定位)
    Winget(&'static str),         // winget install <id>
    Bin { bin, args },            // 运行命令(经 resolve_bin 定位绝对路径)
    Script(&'static str),         // curl -fsSL <url> | bash
    PowerShell(&'static str),     // irm <url> | iex
    Custom,                       // 覆写 install() 实现复杂逻辑
    Manual { url },               // 仅提示官网(macOS 交互终端下自动打开浏览器)
}
```

## 安装计划

`plan::build_plan(installers, selected)`:

1. 依赖闭包(BFS):`depends_on` 声明依赖 + **隐式 homebrew 依赖**(当前平台安装方式为 `Brew` 时自动补上 `homebrew`,组件无需手写)
2. Kahn 拓扑排序,就绪集合按注册下标最小优先(结果确定)
3. 错误:未知依赖 / 循环依赖 / 越界 / 重复选择

执行 (`install_plan`):已安装跳过 → Manual 项归类提示 → 逐个安装;某组件失败继续其余,依赖失败的组件跳过并说明;返回 `InstallReport`(installed / skipped / manual / failed / skipped_by_failure),有失败时 CLI 以非零退出码结束。

## 安装策略(关键项)

| 组件 | macOS | Windows |
|------|-------|---------|
| Homebrew | 官方脚本 + 补 `brew shellenv` | 不适用 |
| fnm | 官方脚本 + rc 初始化行 | winget `Schniz.fnm` |
| Node.js | 解析 fnm 绝对路径 → `fnm install --lts` + `default lts-latest` | 同左 |
| pnpm | 解析 npm(PATH 或 fnm `aliases/default/bin/npm`)→ `npm i -g pnpm` | 同左 |
| JDK | cask `temurin`(跟随最新 GA) | winget `EclipseAdoptium.Temurin.27.JDK` |
| Rustup | `sh.rustup.rs` 脚本 | winget `Rustlang.Rustup` |
| Ollama | brew formula + `brew services start` | winget `Ollama.Ollama` |
| chsrc | brew formula 优先,无 brew 时官方脚本(装到 `~/.local/bin`) | winget `RubyMetric.chsrc` |
| HF 镜像 | rc 写入 `HF_ENDPOINT=https://hf-mirror.com` | `setx HF_ENDPOINT` |
| AI IDE 候选 | 对应 cask(zcode / qoder / claude-code / codex / intellij-idea-ce / pycharm-ce / trae) | 对应 winget ID(ZhipuAI.ZCode / Alibaba.Qoder / …) |

**Ollama 模型清单**(`local_ai/models.rs::MODEL_MANIFEST`,均已验证存在):qwen3:4b、llama3.2:3b、deepseek-r1:7b、gemma3:4b。TTY 下交互选择,`--no-tui` 拉取全部。

## 安装链路注意

子进程无法修改父进程环境,同一次运行内新装的命令不在 PATH 上。所有安装/检测命令经 `detect::resolve_bin` 定位绝对路径,候选目录覆盖:

- macOS:`/opt/homebrew/bin`、`/usr/local/bin`、`~/.local/bin`、fnm 数据目录、`~/.cargo/bin`
- Windows:`%LOCALAPPDATA%\Microsoft\WinGet\Links`、`%LOCALAPPDATA%\fnm`(待实机核实)

## 安装后配置

- **fnm**: rc 追加 `eval "$(fnm env --use-on-cd)"`(查重,避免重复追加)
- **Homebrew**: rc 追加 `eval "$( <brew 路径> shellenv)"`(查重)
- **chsrc**: 不再自动换源;换源由独立的 `mirror-*` 组件显式勾选(`chsrc set npm/pnpm/bun/python/uv/java/rust/rustup/brew`)
- **HF 镜像**: `HF_ENDPOINT` 环境变量

## 扩展指南

新增安装组件:

1. 在 `src/services/setup/<分组>/` 下创建文件,实现 `Installer` trait(声明 `id` / `group` / `steps()` / `is_installed()`,复杂逻辑覆写 `install()`)
2. 在 `SetupService::new()` 中按分组注册(保持同分组连续)
3. 在注册表测试中补命令表断言(`mod.rs::installer_step_snapshots`)

winget 包 ID 安装前先在 [winget-pkgs](https://github.com/microsoft/winget-pkgs) 仓库核实;brew cask 在 [formulae.brew.sh](https://formulae.brew.sh) 核实。
