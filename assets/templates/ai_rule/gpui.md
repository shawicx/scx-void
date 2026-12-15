## GPUI 项目规则

GPUI 是 GPU 加速的 Rust UI 框架，事件循环常驻、状态与渲染由框架托管，编程模型与 CLI / 服务端项目不同。除通用 Cargo 规则外，必须遵守以下约束。

### 构建工具与运行时

1. **必须使用 `cargo` 作为构建与包管理工具**，不得擅自引入其他构建系统
2. Rust edition 与工具链版本（stable / nightly）以 `rust-toolchain.toml` 或 GPUI 版本要求为准，不得擅自更改
3. 应用通过 `gpui::Application` 启动并常驻事件循环；`cargo run` 即启动窗口，不得改为退出式脚本逻辑

### 项目结构约定

遵循项目现有划分，典型结构不得擅自调整一级目录：

- `src/main.rs` — 入口：仅负责启动 `gpui::Application`，不得堆积业务逻辑
- `src/views/` 或 `src/<module>/` — 窗口、视图与组件（遵循项目现有模块划分）
- `assets/` — 字体、图片等静态资源，通过 `AssetSource` 统一加载
- `Cargo.toml` / `Cargo.lock` — 依赖与锁文件（二进制应用必须提交锁文件）

### 状态与渲染（核心模型）

1. 状态通过 `Entity<T>` 持有，**修改状态必须经由 `Context`**，变更后调用 `notify()` 触发刷新，不得绕开 Context 直接改内部数据
2. 视图实现 `Render` trait；渲染函数必须是纯描述，**不得在渲染过程中产生副作用**（修改状态、发起 IO）
3. 事件处理（`on_click` / `subscribe` 等回调）保持简短，复杂逻辑移交后台任务

### 并发与异步

1. **后台任务必须使用 GPUI 执行器**（`BackgroundExecutor` / `ForegroundExecutor` 及 Context 提供的 spawn 系列 API），不得为 UI 逻辑自建线程或引入 tokio
2. **持有 `Context` / `Window` 借用期间不得 `.await`**；需要跨 await 的数据先取出所有权
3. **不得在主线程执行阻塞操作**（文件 IO、网络请求、重计算），一律移交后台执行器

### 构建与测试命令

- `cargo build` — 编译
- `cargo run` — 启动应用
- `cargo test` — 运行所有测试（含 `gpui::TestAppContext` UI 测试）
- `cargo fmt` — 格式化
- `cargo clippy` — 静态检查（必须零警告通过）
- UI 测试使用 GPUI 提供的确定性执行器，不得依赖真实时间或真实渲染结果

### 依赖与配置规则

1. **GPUI 生态尚未发布 1.0，API 变动频繁**：升级 gpui 或组件库（gpui-kit / gpui-component 等）版本必须经用户批准，升级前先确认破坏性变更
2. 组件库按项目现状选用，不得同时混用多套组件体系
3. 主题（颜色、字号、间距）集中定义，不得在组件内散落硬编码样式
4. `unsafe` 代码必须有必要性说明注释，非必要不使用
5. `Cargo.toml` 修改采取合并策略，不得重写整个文件

### 禁止事项

- 不得在主线程阻塞（同步 IO / 长计算 / sleep）
- 不得绕开 GPUI 执行器自建线程操作 UI 状态
- 不得在渲染函数中修改状态或发起副作用操作
- 不得持有 `Context` / `Window` 借用跨越 `.await`
- 不得擅自升级 gpui / 组件库版本（GPUI 未到 1.0，升级需用户明确批准）
- 不得绕过 `AssetSource` 硬编码资源路径
- 不得破坏平台打包配置（app bundle / Info.plist 等）
