//! 开发环境安装服务:分组注册表 + 检测 + 安装计划与执行。

pub mod ai_ide;
pub mod base;
pub mod detect;
pub mod installer;
pub mod java;
pub mod local_ai;
pub mod mirror;
pub mod node;
pub mod plan;
pub mod python;
pub mod rust;

use std::collections::HashSet;
use std::ops::Range;

use crate::errors::ScxVoidError;
use installer::{Group, InstallStep, Installer};
use plan::InstallPlan;

/// 组件元信息(供交互层组装标签与 TUI 输入)
pub struct Component<'a> {
    /// 组件 ID(注册表不变量校验与后续 CLI 参数使用)
    #[allow(dead_code)]
    pub id: &'a str,
    pub name: &'a str,
    pub group_title: &'a str,
    /// 依赖的组件展示名
    pub dep_names: Vec<String>,
    /// 依赖的组件 ID(注册表不变量校验使用)
    #[allow(dead_code)]
    pub dep_ids: Vec<String>,
    /// 是否为手动安装(无自动通道)
    pub manual: bool,
    /// 新机推荐项
    pub recommended: bool,
}

/// 安装结果报告
#[derive(Debug, Default)]
pub struct InstallReport {
    pub installed: Vec<String>,
    /// 检测到已安装而跳过
    pub skipped: Vec<String>,
    /// (组件名, 官网地址)
    pub manual: Vec<(String, String)>,
    /// (组件名, 失败原因)
    pub failed: Vec<(String, String)>,
    /// (组件名, 未安装成功的依赖名)
    pub skipped_by_failure: Vec<(String, String)>,
}

pub struct SetupService {
    installers: Vec<Box<dyn Installer>>,
}

impl SetupService {
    /// 全部组件注册表(注册顺序即展示顺序,同分组组件连续排列)
    pub fn new() -> Self {
        let installers: Vec<Box<dyn Installer>> = vec![
            // 基础工具
            #[cfg(target_os = "macos")]
            Box::new(base::homebrew::HomebrewInstaller),
            // AI IDE
            Box::new(ai_ide::zed::ZedInstaller),
            Box::new(ai_ide::cursor::CursorInstaller),
            Box::new(ai_ide::vscode::VscodeInstaller),
            Box::new(ai_ide::webstorm::WebstormInstaller),
            Box::new(ai_ide::claude_code::ClaudeCodeInstaller),
            Box::new(ai_ide::codex::CodexInstaller),
            Box::new(ai_ide::intellij::IntellijIdeaCeInstaller),
            Box::new(ai_ide::pycharm::PycharmCeInstaller),
            Box::new(ai_ide::trae::TraeInstaller),
            Box::new(ai_ide::zcode::ZcodeInstaller),
            Box::new(ai_ide::qoder::QoderInstaller),
            // Node.js / 前端
            Box::new(node::fnm::FnmInstaller),
            Box::new(node::node::NodeInstaller),
            Box::new(node::pnpm::PnpmInstaller),
            Box::new(node::bun::BunInstaller),
            // Python
            Box::new(python::uv::UvInstaller),
            Box::new(python::python::PythonInstaller),
            Box::new(python::poetry::PoetryInstaller),
            Box::new(python::ruff::RuffInstaller),
            // Java
            Box::new(java::jdk::JdkInstaller),
            Box::new(java::maven::MavenInstaller),
            Box::new(java::gradle::GradleInstaller),
            #[cfg(target_os = "macos")]
            Box::new(java::sdkman::SdkmanInstaller),
            // Rust
            Box::new(rust::rustup::RustupInstaller),
            Box::new(rust::toolchain::RustToolchainInstaller),
            // 本地 AI
            Box::new(local_ai::ollama::OllamaInstaller),
            Box::new(local_ai::models::OllamaModelsInstaller),
            Box::new(local_ai::huggingface::HuggingfaceCliInstaller),
            // 镜像加速
            Box::new(mirror::chsrc::ChsrcInstaller),
            Box::new(mirror::npm::NpmMirrorInstaller),
            Box::new(mirror::npm::PnpmMirrorInstaller),
            Box::new(mirror::npm::BunMirrorInstaller),
            Box::new(mirror::pypi::PyPiMirrorInstaller),
            Box::new(mirror::uv::UvMirrorInstaller),
            Box::new(mirror::java::JavaMirrorInstaller),
            Box::new(mirror::rust::CargoMirrorInstaller),
            Box::new(mirror::rust::RustupMirrorInstaller),
            #[cfg(target_os = "macos")]
            Box::new(mirror::brew::BrewMirrorInstaller),
            Box::new(mirror::hf::HfMirrorInstaller),
        ];
        Self { installers }
    }

    /// 注入安装器列表(测试用)
    #[allow(dead_code)]
    pub fn from_installers(installers: Vec<Box<dyn Installer>>) -> Self {
        Self { installers }
    }

    pub fn len(&self) -> usize {
        self.installers.len()
    }

    /// 组件名列表(不执行检测子进程;检测用 detect_index 异步进行)
    pub fn installer_names_only(&self) -> Vec<String> {
        self.installers
            .iter()
            .map(|i| i.name().to_string())
            .collect()
    }

    /// 检测指定下标的组件(阻塞子进程调用,供后台线程使用)
    pub fn detect_index(&self, idx: usize) -> Option<String> {
        self.installers.get(idx)?.is_installed()
    }

    /// 组件元信息
    pub fn components(&self) -> Vec<Component<'_>> {
        self.installers
            .iter()
            .map(|i| {
                let dep_names = i.depends_on().iter().map(|dep| self.name_of(dep)).collect();
                let dep_ids = i.depends_on().iter().map(|dep| dep.to_string()).collect();
                Component {
                    id: i.id(),
                    name: i.name(),
                    group_title: i.group().title(),
                    dep_names,
                    dep_ids,
                    manual: matches!(i.steps().current(), InstallStep::Manual { .. }),
                    recommended: i.recommended(),
                }
            })
            .collect()
    }

    /// 分组与对应的注册表下标区间(同分组连续)
    pub fn groups(&self) -> Vec<(Group, Range<usize>)> {
        let mut out: Vec<(Group, Range<usize>)> = Vec::new();
        for (idx, inst) in self.installers.iter().enumerate() {
            let group = inst.group();
            match out.last_mut() {
                Some((last, range)) if *last == group => range.end = idx + 1,
                _ => out.push((group, idx..idx + 1)),
            }
        }
        out
    }

    /// 由选中的下标生成安装计划
    pub fn plan(&self, selected: &[usize]) -> Result<InstallPlan, ScxVoidError> {
        plan::build_plan(&self.installers, selected)
    }

    /// 渲染安装计划文本(供确认页打印)
    pub fn render_plan_text(&self, plan: &InstallPlan) -> String {
        if plan.steps.is_empty() {
            return "安装计划为空(未选择任何组件)".to_string();
        }
        let added_set: HashSet<usize> = plan.added.iter().copied().collect();
        let mut lines = vec![format!(
            "安装计划(共 {} 步,自动补全 {} 个依赖):",
            plan.steps.len(),
            plan.added.len()
        )];
        for (pos, &idx) in plan.steps.iter().enumerate() {
            let inst = &self.installers[idx];
            let mut note = String::new();
            if added_set.contains(&idx) {
                // 列出选中组件中直接依赖它的(至多两个,避免行过长)
                let users: Vec<&str> = plan
                    .steps
                    .iter()
                    .filter(|&&j| !added_set.contains(&j))
                    .filter(|&&j| self.installers[j].depends_on().contains(&inst.id()))
                    .map(|&j| self.installers[j].name())
                    .take(2)
                    .collect();
                if users.is_empty() {
                    note = "(自动补全)".to_string();
                } else {
                    note = format!("(自动补全: {} 的依赖)", users.join(", "));
                }
            }
            if inst.is_installed().is_some() {
                if !note.is_empty() {
                    note.push(' ');
                }
                note.push_str("(已安装,将跳过)");
            }
            lines.push(format!("  {}. {} {}", pos + 1, inst.name(), note));
        }
        lines.push("已安装的组件会被跳过。".to_string());
        lines.join("\n")
    }

    /// 按计划执行安装(子进程继承 stdio;失败继续,依赖失败的组件跳过)
    pub fn install_plan(&self, plan: &InstallPlan) -> InstallReport {
        let mut report = InstallReport::default();
        let mut failed_ids: HashSet<&str> = HashSet::new();
        let mut not_installed_ids: HashSet<&str> = HashSet::new();
        let total = plan.steps.len();

        for (pos, &idx) in plan.steps.iter().enumerate() {
            let inst = &self.installers[idx];

            // 依赖安装失败或被跳过 → 跳过本组件并说明
            let broken = inst
                .depends_on()
                .iter()
                .find(|dep| failed_ids.contains(&**dep) || not_installed_ids.contains(&**dep));
            if let Some(dep) = broken {
                let dep_name = self.name_of(dep);
                println!("跳过 {}(依赖的 {} 未安装成功)", inst.name(), dep_name);
                report
                    .skipped_by_failure
                    .push((inst.name().to_string(), dep_name));
                not_installed_ids.insert(inst.id());
                continue;
            }

            if inst.is_installed().is_some() {
                println!("{} 已安装,跳过", inst.name());
                report.skipped.push(inst.name().to_string());
                continue;
            }

            if let InstallStep::Manual { url } = inst.steps().current() {
                println!("{} 需手动安装,请访问: {}", inst.name(), url);
                installer::open_url(url);
                report
                    .manual
                    .push((inst.name().to_string(), url.to_string()));
                continue;
            }

            println!("[{}/{}] 正在安装 {}...", pos + 1, total, inst.name());
            match inst.install() {
                Ok(()) => {
                    println!("{} 安装完成 ✓", inst.name());
                    report.installed.push(inst.name().to_string());
                }
                Err(e) => {
                    eprintln!("{}", e);
                    println!("{} 安装失败,继续安装剩余组件…", inst.name());
                    report.failed.push((inst.name().to_string(), e.to_string()));
                    failed_ids.insert(inst.id());
                }
            }
        }
        report
    }

    /// 依赖 ID → 展示名(ID 不在注册表时原样返回)
    fn name_of(&self, id: &str) -> String {
        self.installers
            .iter()
            .find(|i| i.id() == id)
            .map(|i| i.name().to_string())
            .unwrap_or_else(|| id.to_string())
    }
}

#[cfg(test)]
pub(crate) mod test_fixtures {
    //! 假安装器:供本模块与 plan 模块的单测注入。

    use super::installer::{Group, InstallStep, InstallSteps, Installer};
    use crate::errors::ScxVoidError;

    pub struct Fake {
        pub id: &'static str,
        pub name: &'static str,
        pub group: Group,
        pub deps: &'static [&'static str],
        pub installed: Option<&'static str>,
        pub fail: bool,
        pub step: InstallStep,
    }

    impl Fake {
        pub fn new(id: &'static str) -> Self {
            Self {
                id,
                name: id,
                group: Group::Node,
                deps: &[],
                installed: None,
                fail: false,
                step: InstallStep::Custom,
            }
        }

        pub fn with_deps(mut self, deps: &'static [&'static str]) -> Self {
            self.deps = deps;
            self
        }

        pub fn with_version(mut self, version: &'static str) -> Self {
            self.installed = Some(version);
            self
        }

        pub fn with_fail(mut self) -> Self {
            self.fail = true;
            self
        }

        pub fn with_step(mut self, step: InstallStep) -> Self {
            self.step = step;
            self
        }

        pub fn boxed(self) -> Box<dyn Installer> {
            Box::new(self)
        }
    }

    impl Installer for Fake {
        fn id(&self) -> &'static str {
            self.id
        }

        fn name(&self) -> &str {
            self.name
        }

        fn group(&self) -> Group {
            self.group
        }

        fn depends_on(&self) -> &'static [&'static str] {
            self.deps
        }

        fn steps(&self) -> InstallSteps {
            InstallSteps {
                macos: self.step,
                windows: self.step,
            }
        }

        fn is_installed(&self) -> Option<String> {
            self.installed.map(|v| v.to_string())
        }

        fn install(&self) -> Result<(), ScxVoidError> {
            if self.fail {
                Err(ScxVoidError::GeneralError(format!(
                    "{} 安装失败(模拟)",
                    self.name
                )))
            } else {
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::installer::ALL_GROUPS;
    use super::test_fixtures::Fake;
    use super::*;
    use crate::services::setup::ai_ide::cursor::CursorInstaller;
    use crate::services::setup::ai_ide::vscode::VscodeInstaller;
    use crate::services::setup::ai_ide::webstorm::WebstormInstaller;
    use crate::services::setup::ai_ide::zed::ZedInstaller;
    use crate::services::setup::node::bun::BunInstaller;
    use crate::services::setup::node::fnm::FnmInstaller;
    use crate::services::setup::node::node::NodeInstaller;
    use crate::services::setup::node::pnpm::PnpmInstaller;

    #[test]
    fn registry_invariants() {
        let service = SetupService::new();
        let n = service.len();

        // id 唯一
        let mut ids: Vec<&str> = service.components().iter().map(|c| c.id).collect();
        ids.sort_unstable();
        let id_count = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), id_count);

        // 组件数(macOS 40 个;Windows 37 个:无 homebrew / sdkman / mirror-brew)
        #[cfg(target_os = "macos")]
        assert_eq!(n, 40);
        #[cfg(target_os = "windows")]
        assert_eq!(n, 37);

        // 依赖 ID 均存在
        let all_ids: HashSet<&str> = service.components().iter().map(|c| c.id).collect();
        for c in service.components() {
            for dep in &c.dep_ids {
                assert!(all_ids.contains(dep.as_str()), "未知依赖: {}", dep);
            }
        }

        // 分组连续且按 ALL_GROUPS 顺序
        let groups = service.groups();
        let mut covered = 0;
        for (_, range) in &groups {
            assert_eq!(range.start, covered);
            covered = range.end;
        }
        assert_eq!(covered, n);
        let group_seq: Vec<Group> = groups.iter().map(|(g, _)| *g).collect();
        let expected: Vec<Group> = ALL_GROUPS
            .iter()
            .copied()
            .filter(|g| group_seq.contains(g))
            .collect();
        assert_eq!(group_seq, expected);

        // 无环:全选可生成计划
        let all: Vec<usize> = (0..n).collect();
        assert!(service.plan(&all).is_ok());
    }

    #[test]
    fn installer_step_snapshots() {
        // zed:官方脚本 / winget,推荐项
        assert!(ZedInstaller.recommended());
        assert!(matches!(
            ZedInstaller.steps().macos,
            InstallStep::Script("https://zed.dev/install.sh")
        ));
        assert!(matches!(
            ZedInstaller.steps().windows,
            InstallStep::Winget("ZedIndustries.Zed")
        ));

        // cursor:macOS 手动 / winget Anysphere
        assert!(matches!(
            CursorInstaller.steps().macos,
            InstallStep::Manual {
                url: "https://cursor.com/download"
            }
        ));
        assert!(matches!(
            CursorInstaller.steps().windows,
            InstallStep::Winget("Anysphere.Cursor")
        ));

        // vscode:brew cask / winget
        assert!(matches!(
            VscodeInstaller.steps().macos,
            InstallStep::Brew {
                cask: true,
                name: "visual-studio-code"
            }
        ));
        assert!(matches!(
            VscodeInstaller.steps().windows,
            InstallStep::Winget("Microsoft.VisualStudioCode")
        ));

        // webstorm
        assert!(matches!(
            WebstormInstaller.steps().macos,
            InstallStep::Brew {
                cask: true,
                name: "webstorm"
            }
        ));
        assert!(matches!(
            WebstormInstaller.steps().windows,
            InstallStep::Winget("JetBrains.WebStorm")
        ));

        // fnm / bun
        assert!(matches!(
            FnmInstaller.steps().windows,
            InstallStep::Winget("Schniz.fnm")
        ));
        assert!(matches!(
            BunInstaller.steps().macos,
            InstallStep::Script("https://bun.sh/install")
        ));
        assert!(matches!(
            BunInstaller.steps().windows,
            InstallStep::PowerShell("https://bun.sh/install.ps1")
        ));

        // 依赖声明
        assert_eq!(NodeInstaller.depends_on(), &["fnm"]);
        assert_eq!(PnpmInstaller.depends_on(), &["node"]);

        // 推荐项
        assert!(FnmInstaller.recommended());
        assert!(NodeInstaller.recommended());
        assert!(PnpmInstaller.recommended());
        assert!(!CursorInstaller.recommended());
        assert!(!VscodeInstaller.recommended());
    }

    #[test]
    fn install_plan_skips_installed_and_manual() {
        let service = SetupService::from_installers(vec![
            Fake::new("a").with_version("1.0").boxed(),
            Fake::new("b")
                .with_step(InstallStep::Manual {
                    url: "https://example.invalid",
                })
                .boxed(),
            Fake::new("c").boxed(),
        ]);
        let plan = service.plan(&[0, 1, 2]).unwrap();
        let report = service.install_plan(&plan);
        assert_eq!(report.skipped, vec!["a"]);
        assert_eq!(
            report.manual,
            vec![("b".to_string(), "https://example.invalid".to_string())]
        );
        assert_eq!(report.installed, vec!["c"]);
        assert!(report.failed.is_empty());
        assert!(report.skipped_by_failure.is_empty());
    }

    #[test]
    fn install_plan_reports_failures_and_skips_dependents() {
        let service = SetupService::from_installers(vec![
            Fake::new("a").with_fail().boxed(),
            Fake::new("b").with_deps(&["a"]).boxed(),
            Fake::new("c").boxed(),
        ]);
        let plan = service.plan(&[0, 1, 2]).unwrap();
        let report = service.install_plan(&plan);
        assert_eq!(report.failed.len(), 1);
        assert_eq!(report.failed[0].0, "a");
        assert_eq!(
            report.skipped_by_failure,
            vec![("b".to_string(), "a".to_string())]
        );
        assert_eq!(report.installed, vec!["c"]);
    }

    #[test]
    fn render_plan_text_annotates_added_and_installed() {
        let service = SetupService::from_installers(vec![
            Fake::new("fnm").with_version("1.0").boxed(),
            Fake::new("node").with_deps(&["fnm"]).boxed(),
            Fake::new("pnpm").with_deps(&["node"]).boxed(),
        ]);
        let plan = service.plan(&[2]).unwrap();
        let text = service.render_plan_text(&plan);
        assert!(text.contains("安装计划(共 3 步,自动补全 2 个依赖)"));
        // fnm 是 pnpm 的传递依赖(无直接依赖它的选中项),标注为普通自动补全
        assert!(text.contains("1. fnm (自动补全) (已安装,将跳过)"));
        assert!(text.contains("2. node (自动补全: pnpm 的依赖)"));
        assert!(text.contains("3. pnpm"));
        assert!(text.contains("已安装的组件会被跳过。"));
    }

    #[test]
    fn render_plan_text_empty_selection() {
        let service = SetupService::from_installers(vec![]);
        let plan = service.plan(&[]).unwrap();
        assert_eq!(
            service.render_plan_text(&plan),
            "安装计划为空(未选择任何组件)"
        );
    }
}
