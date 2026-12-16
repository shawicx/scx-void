use crate::errors::ScxVoidError;
use crate::services::release::{self, detect::DetectedProject, ProjectKind, ReleaseContext};
use crate::tui::{self, TuiRunError};
use clap::Args;
use dialoguer::{Confirm, Select};
use semver::Version;
use std::path::{Component, Path, PathBuf};

#[derive(Args, Debug)]
pub struct ReleaseArgs {
    /// 目标项目类型（node/tauri/android/swift）。多项目仓库按类型过滤
    #[arg(short, long, value_name = "TYPE")]
    pub r#type: Option<String>,

    /// 多项目仓库中指定项目目录（相对当前目录或仓库根）
    #[arg(long, value_name = "DIR")]
    pub path: Option<String>,

    /// 递增 patch 版本（1.2.3 → 1.2.4）
    #[arg(long, group = "bump")]
    pub patch: bool,

    /// 递增 minor 版本（1.2.3 → 1.3.0）
    #[arg(long, group = "bump")]
    pub minor: bool,

    /// 递增 major 版本（1.2.3 → 2.0.0）
    #[arg(long, group = "bump")]
    pub major: bool,

    /// 演练模式：打印将执行的步骤，不实际执行
    #[arg(long = "dry-run")]
    pub dry_run: bool,

    /// 跳过发布确认
    #[arg(short, long)]
    pub yes: bool,

    /// 跳过 git push
    #[arg(long)]
    pub no_push: bool,

    /// 发布到 npm
    #[arg(long, group = "npm_publish")]
    pub publish: bool,

    /// 跳过 npm publish（如由 GitHub CI 完成发布）
    #[arg(long, group = "npm_publish")]
    pub no_publish: bool,
}

pub async fn run_release(args: ReleaseArgs) -> Result<(), ScxVoidError> {
    let cwd = std::env::current_dir()
        .map_err(|e| ScxVoidError::GeneralError(format!("无法获取当前目录: {}", e)))?;
    let root = release::git::repo_root(&cwd)?;
    release::common_preflight(&root)?;

    let projects = release::detect::scan_projects(&root)?;
    if projects.is_empty() {
        return Err(ScxVoidError::ReleaseProjectNotDetected(
            "未检测到可发布项目（支持 node / tauri / android / swift，会自动扫描仓库子目录）"
                .to_string(),
        ));
    }
    let candidates = filter_candidates(&root, &projects, &cwd, &args)?;

    // TUI 路径：交互模式下单屏确认发布选项（项目/递增类型/npm/推送）；
    // git/npm 子进程在 TUI 退出后的正常终端执行
    if !args.yes && !args.dry_run && !tui::is_disabled() {
        let entries: Vec<tui::release::ProjectEntry> = candidates
            .iter()
            .map(|p| {
                Ok(tui::release::ProjectEntry {
                    project: p.clone(),
                    current_version: release::read_current_version(&root, p)?,
                })
            })
            .collect::<Result<Vec<_>, ScxVoidError>>()?;
        let input = tui::release::ReleaseTuiInput {
            projects: entries,
            cwd_project: cwd_project_index(&root, &candidates, &cwd),
            bump_default: bump_default_index(&args),
            publish_default: !args.no_publish,
            push_default: !args.no_push,
        };
        match tui::release::run(input).await {
            Ok(Some(choice)) => {
                execute_release(&root, &args, choice)?;
                return Ok(());
            }
            Ok(None) => {
                println!("已取消");
                return Ok(());
            }
            // 非 TTY / 初始化失败：回退问答模式
            Err(TuiRunError::Unavailable) => {}
            Err(TuiRunError::Failed(e)) => {
                return Err(ScxVoidError::GeneralError(format!("TUI 界面错误: {}", e)));
            }
        }
    }

    if projects.len() > 1 {
        println!("检测到 {} 个可发布项目:", projects.len());
        for (i, p) in projects.iter().enumerate() {
            println!("  {}. {}  {}", i + 1, p.kind.as_str(), p.display_path());
        }
        println!();
    }
    let project = select_project(&candidates, &root, &cwd, &args)?;
    println!(
        "目标项目: {}（{}）",
        project.kind.as_str(),
        project.display_path()
    );

    let current = release::read_current_version(&root, &project)?;
    println!("当前版本: {}", current);

    let bump_kind = if args.patch {
        release::BumpKind::Patch
    } else if args.minor {
        release::BumpKind::Minor
    } else if args.major {
        release::BumpKind::Major
    } else {
        prompt_bump(&current)?
    };
    let new = release::version::bump(&current, bump_kind);
    let tag = project.tag_for(&new);
    println!("目标版本: {} → {}（tag: {}）", current, new, tag);

    let no_publish = if args.publish {
        false
    } else if args.no_publish {
        true
    } else if project.kind == ProjectKind::Node {
        // 未显式指定时交互询问；--yes / --dry-run 跳过询问并保持默认发布
        if args.yes || args.dry_run {
            false
        } else {
            !Confirm::new()
                .with_prompt("是否发布到 npm？（发布已由 GitHub CI 完成时选否）")
                .default(true)
                .interact()
                .map_err(|e| ScxVoidError::GeneralError(e.to_string()))?
        }
    } else {
        true
    };

    let ctx = ReleaseContext {
        new_version: new.to_string(),
        tag: tag.clone(),
        dry_run: args.dry_run,
        no_push: args.no_push,
        no_publish,
    };
    let steps = match project.kind {
        ProjectKind::Node => release::node::plan(&root, &project, &ctx)?,
        ProjectKind::Tauri => release::tauri::plan(&root, &project, &ctx)?,
        ProjectKind::Android => release::android::plan(&root, &project, &ctx)?,
        ProjectKind::Swift => release::swift::plan(&root, &project, &ctx)?,
    };

    if args.dry_run {
        println!("\n[dry-run] 以下步骤不会实际执行:");
    } else if !args.yes {
        let confirmed = Confirm::new()
            .with_prompt(format!("确认发布 {}（{}）", tag, project.kind.as_str()))
            .interact()
            .map_err(|e| ScxVoidError::GeneralError(e.to_string()))?;
        if !confirmed {
            println!("已取消");
            return Ok(());
        }
    }

    release::execute_steps(&steps, &root, args.dry_run)?;

    if args.dry_run {
        println!("\n[dry-run] 演练完成，未修改任何文件");
    } else {
        println!("\n发布完成: {}", tag);
    }
    Ok(())
}

/// 执行 TUI 确认后的发布流程（--dry-run / --yes 不会进入 TUI，此路径恒为实际执行）
fn execute_release(
    root: &Path,
    args: &ReleaseArgs,
    choice: tui::release::ReleaseChoice,
) -> Result<(), ScxVoidError> {
    let new = release::version::bump(&choice.current_version, choice.bump);
    let tag = choice.project.tag_for(&new);
    println!(
        "目标项目: {}（{}）",
        choice.project.kind.as_str(),
        choice.project.display_path()
    );
    println!("当前版本: {}", choice.current_version);
    println!(
        "目标版本: {} → {}（tag: {}）",
        choice.current_version, new, tag
    );

    let no_publish = if choice.project.kind == ProjectKind::Node {
        !choice.publish
    } else {
        true
    };
    let ctx = ReleaseContext {
        new_version: new.to_string(),
        tag: tag.clone(),
        dry_run: args.dry_run,
        no_push: !choice.push,
        no_publish,
    };
    let steps = match choice.project.kind {
        ProjectKind::Node => release::node::plan(root, &choice.project, &ctx)?,
        ProjectKind::Tauri => release::tauri::plan(root, &choice.project, &ctx)?,
        ProjectKind::Android => release::android::plan(root, &choice.project, &ctx)?,
        ProjectKind::Swift => release::swift::plan(root, &choice.project, &ctx)?,
    };
    release::execute_steps(&steps, root, args.dry_run)?;
    println!("\n发布完成: {}", tag);
    Ok(())
}

/// 按 --path / --type 过滤候选项目；均未指定时返回全部
fn filter_candidates(
    root: &Path,
    projects: &[DetectedProject],
    cwd: &Path,
    args: &ReleaseArgs,
) -> Result<Vec<DetectedProject>, ScxVoidError> {
    if let Some(raw) = &args.path {
        return resolve_by_path(root, projects, cwd, raw).map(|p| vec![p]);
    }
    if let Some(t) = &args.r#type {
        let kind = ProjectKind::parse(t).ok_or_else(|| {
            ScxVoidError::ReleaseProjectNotDetected(format!(
                "--type '{}' 无效，可选: node, tauri, android, swift",
                t
            ))
        })?;
        let matched: Vec<_> = projects
            .iter()
            .filter(|p| p.kind == kind)
            .cloned()
            .collect();
        if matched.is_empty() {
            return Err(ScxVoidError::ReleaseProjectNotDetected(format!(
                "未找到类型为 {} 的项目",
                kind.as_str()
            )));
        }
        return Ok(matched);
    }
    Ok(projects.to_vec())
}

/// 当前目录所在候选项目下标（最深者优先）
fn cwd_project_index(root: &Path, candidates: &[DetectedProject], cwd: &Path) -> Option<usize> {
    let cwd_abs = cwd.canonicalize().unwrap_or_else(|_| cwd.to_path_buf());
    candidates
        .iter()
        .enumerate()
        .filter(|(_, p)| cwd_abs.starts_with(root.join(&p.rel_dir)))
        .max_by_key(|(_, p)| p.rel_dir.len())
        .map(|(i, _)| i)
}

/// 命令行指定的递增类型下标（0 patch / 1 minor / 2 major，缺省 patch）
fn bump_default_index(args: &ReleaseArgs) -> usize {
    if args.minor {
        1
    } else if args.major {
        2
    } else {
        0
    }
}

/// 定位要发布的项目（候选已按 --path/--type 过滤）：
/// 交互模式多候选时列出供选择（当前目录所在项目默认高亮）；
/// --yes / --dry-run 无法交互，当前目录所在项目自动选中，否则按唯一性或报错
fn select_project(
    candidates: &[DetectedProject],
    root: &Path,
    cwd: &Path,
    args: &ReleaseArgs,
) -> Result<DetectedProject, ScxVoidError> {
    let containing = cwd_project_index(root, candidates, cwd);

    // 非交互（--yes / --dry-run）：所在项目直接选中，避免脚本中断
    if args.yes || args.dry_run {
        if let Some(i) = containing {
            return Ok(candidates[i].clone());
        }
        return match candidates.len() {
            1 => Ok(candidates[0].clone()),
            _ => Err(ambiguous_error(candidates)),
        };
    }

    match candidates.len() {
        1 => Ok(candidates[0].clone()),
        _ => {
            let items: Vec<String> = candidates
                .iter()
                .map(|p| format!("{}  {}", p.kind.as_str(), p.display_path()))
                .collect();
            let default = containing.unwrap_or(0);
            let selected = Select::new()
                .with_prompt("选择要发布的项目")
                .items(&items)
                .default(default)
                .interact()
                .map_err(|e| ScxVoidError::GeneralError(e.to_string()))?;
            Ok(candidates[selected].clone())
        }
    }
}

fn ambiguous_error(candidates: &[DetectedProject]) -> ScxVoidError {
    let list = candidates
        .iter()
        .map(|p| format!("  {}（{}）", p.kind.as_str(), p.display_path()))
        .collect::<Vec<_>>()
        .join("\n");
    ScxVoidError::ReleaseProjectNotDetected(format!("检测到多个项目，请用 --path 指定:\n{}", list))
}

/// 解析 --path：路径即项目目录或其子目录时，选中包含它的（最深）项目
fn resolve_by_path(
    root: &Path,
    projects: &[DetectedProject],
    cwd: &Path,
    raw: &str,
) -> Result<DetectedProject, ScxVoidError> {
    let given = Path::new(raw);
    let abs = if given.is_absolute() {
        given.to_path_buf()
    } else {
        cwd.join(given)
    };
    let abs = normalize(&abs);
    let abs = if abs.exists() {
        abs.canonicalize().unwrap_or(abs)
    } else {
        abs
    };
    if !abs.starts_with(root) {
        return Err(ScxVoidError::ReleaseProjectNotDetected(format!(
            "--path '{}' 不在仓库内",
            raw
        )));
    }
    let mut hits: Vec<&DetectedProject> = projects
        .iter()
        .filter(|p| abs.starts_with(root.join(&p.rel_dir)))
        .collect();
    match hits.len() {
        0 => {
            let list = projects
                .iter()
                .map(|p| format!("  {}（{}）", p.kind.as_str(), p.display_path()))
                .collect::<Vec<_>>()
                .join("\n");
            Err(ScxVoidError::ReleaseProjectNotDetected(format!(
                "--path '{}' 下未找到项目，仓库内检测到的项目:\n{}",
                raw, list
            )))
        }
        _ => {
            hits.sort_by_key(|p| std::cmp::Reverse(p.rel_dir.len()));
            Ok(hits[0].clone())
        }
    }
}

/// 词法归一化：消解 `.` / `..`，不触碰文件系统
fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn prompt_bump(current: &Version) -> Result<release::BumpKind, ScxVoidError> {
    let candidates = [
        release::BumpKind::Patch,
        release::BumpKind::Minor,
        release::BumpKind::Major,
    ];
    let items: Vec<String> = candidates
        .iter()
        .map(|k| {
            format!(
                "{}: {} → {}",
                k.as_str(),
                current,
                release::version::bump(current, *k)
            )
        })
        .collect();
    let selected = Select::new()
        .with_prompt("选择版本递增类型")
        .items(&items)
        .default(0)
        .interact()
        .map_err(|e| ScxVoidError::GeneralError(e.to_string()))?;
    Ok(candidates[selected])
}
