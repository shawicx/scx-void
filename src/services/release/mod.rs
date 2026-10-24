pub mod android;
pub mod detect;
pub mod git;
pub mod node;
pub mod swift;
pub mod tauri;
pub mod version;

pub use detect::{DetectedProject, ProjectKind};
pub use version::BumpKind;

use crate::errors::ScxVoidError;
use semver::Version;
use std::path::Path;

pub struct ReleaseContext {
    pub new_version: String,
    /// 本次发布的 git tag；多项目仓库的子项目带目录前缀（如 desktop-v1.2.0）
    pub tag: String,
    pub dry_run: bool,
    pub no_push: bool,
    pub no_publish: bool,
}

/// 拼接仓库根相对路径（"." 表示根项目）
pub fn rel_path(dir: &str, file: &str) -> String {
    if dir == "." {
        file.to_string()
    } else {
        format!("{}/{}", dir, file)
    }
}

/// 读取项目当前版本：Node/Tauri 读 package.json，Android 读 versionName，Swift 读 MARKETING_VERSION
pub fn read_current_version(root: &Path, project: &DetectedProject) -> Result<Version, ScxVoidError> {
    match project.kind {
        ProjectKind::Node | ProjectKind::Tauri => {
            version::read_package_version(&root.join(&project.rel_dir))
        }
        ProjectKind::Android => {
            let file = project.manifest.as_deref().unwrap_or_default();
            android::read_version(&root.join(file))
        }
        ProjectKind::Swift => {
            let file = project.manifest.as_deref().unwrap_or_default();
            swift::read_version(&root.join(file))
        }
    }
}

/// 各项目 plan 的公共前置检查：tag 冲突、remote 存在性；返回当前分支
fn git_precheck(root: &Path, ctx: &ReleaseContext) -> Result<String, ScxVoidError> {
    if git::tag_exists(root, &ctx.tag)? {
        return Err(ScxVoidError::TagAlreadyExists(ctx.tag.clone()));
    }
    if !ctx.dry_run && !ctx.no_push && !git::has_remote(root)? {
        return Err(ScxVoidError::GitRemoteMissing);
    }
    git::current_branch(root)
}

/// release commit → tag → 推送 的公共收尾步骤
fn common_git_steps(paths: Vec<String>, ctx: &ReleaseContext, branch: &str) -> Vec<ReleaseStep> {
    let mut steps = vec![
        ReleaseStep::GitAdd { paths },
        ReleaseStep::GitCommit {
            message: format!("chore: release {}", ctx.tag),
        },
        ReleaseStep::GitTag { tag: ctx.tag.clone() },
    ];
    if !ctx.no_push {
        steps.push(ReleaseStep::GitPush {
            branch: branch.to_string(),
        });
        steps.push(ReleaseStep::GitPushTag { tag: ctx.tag.clone() });
    }
    steps
}

pub enum ReleaseStep {
    BumpNodeVersion {
        /// 项目目录（相对仓库根）
        dir: String,
        new_version: String,
    },
    BumpTauriVersion {
        dir: String,
        new_version: String,
    },
    BumpAndroidVersion {
        /// 应用模块构建脚本（相对仓库根）
        file: String,
        new_version: String,
    },
    BumpSwiftVersion {
        /// project.pbxproj（相对仓库根）
        file: String,
        new_version: String,
    },
    GitAdd {
        paths: Vec<String>,
    },
    GitCommit {
        message: String,
    },
    GitTag {
        tag: String,
    },
    GitPush {
        branch: String,
    },
    GitPushTag {
        tag: String,
    },
    NpmPublish {
        dir: String,
    },
}

impl ReleaseStep {
    pub fn describe(&self) -> String {
        match self {
            Self::BumpNodeVersion { dir, new_version } => {
                format!("更新 {} 版本为 {}", rel_path(dir, "package.json"), new_version)
            }
            Self::BumpTauriVersion { dir, new_version } => {
                if dir == "." {
                    format!("同步更新 package.json / tauri.conf.json / Cargo.toml 版本为 {}", new_version)
                } else {
                    format!(
                        "同步更新 {} 下 package.json / tauri.conf.json / Cargo.toml 版本为 {}",
                        dir, new_version
                    )
                }
            }
            Self::BumpAndroidVersion { file, new_version } => {
                format!("更新 {} 的 versionName 为 {}（versionCode 自增）", file, new_version)
            }
            Self::BumpSwiftVersion { file, new_version } => {
                format!(
                    "更新 {} 的 MARKETING_VERSION 为 {}（CURRENT_PROJECT_VERSION 自增）",
                    file, new_version
                )
            }
            Self::GitAdd { paths } => format!("git add {}", paths.join(" ")),
            Self::GitCommit { message } => format!("git commit -m \"{}\"", message),
            Self::GitTag { tag } => format!("git tag {}", tag),
            Self::GitPush { branch } => format!("git push origin {}", branch),
            Self::GitPushTag { tag } => format!("git push origin {}", tag),
            Self::NpmPublish { dir } => {
                if dir == "." {
                    "npm publish".to_string()
                } else {
                    format!("npm publish（在 {} 目录执行）", dir)
                }
            }
        }
    }

    pub fn execute(&self, cwd: &Path) -> Result<(), ScxVoidError> {
        match self {
            Self::BumpNodeVersion { dir, new_version } => {
                version::write_package_version(&cwd.join(dir), new_version)
            }
            Self::BumpTauriVersion { dir, new_version } => {
                let project_dir = cwd.join(dir);
                version::write_package_version(&project_dir, new_version)?;
                let src_tauri = project_dir.join("src-tauri");
                let conf_updated = version::write_tauri_conf_version(&src_tauri, new_version)?;
                version::write_cargo_toml_version(&src_tauri, new_version)?;
                if !conf_updated {
                    println!("  tauri.conf.json 使用版本引用（../package.json），已跳过");
                }
                println!("  提示: src-tauri/Cargo.lock 未更新，下次构建时自动同步");
                Ok(())
            }
            Self::BumpAndroidVersion { file, new_version } => {
                android::write_version(&cwd.join(file), new_version)
            }
            Self::BumpSwiftVersion { file, new_version } => {
                swift::write_version(&cwd.join(file), new_version)
            }
            Self::GitAdd { paths } => {
                let refs: Vec<&str> = paths.iter().map(|s| s.as_str()).collect();
                git::add(cwd, &refs)
            }
            Self::GitCommit { message } => {
                git::commit(cwd, message)?;
                // pre-commit hook 可能修改文件导致提交后又出现脏工作区
                if !git::is_clean(cwd)? {
                    return Err(ScxVoidError::GitCommandFailed {
                        command: "git commit".to_string(),
                        reason: "提交后工作区仍有改动（pre-commit hook 修改了文件？），请手动处理后重试"
                            .to_string(),
                    });
                }
                Ok(())
            }
            Self::GitTag { tag } => git::create_tag(cwd, tag),
            Self::GitPush { branch } => git::push_branch(cwd, branch),
            Self::GitPushTag { tag } => git::push_tag(cwd, tag),
            Self::NpmPublish { dir } => {
                let output = duct::cmd("npm", &["publish"])
                    .dir(cwd.join(dir))
                    .run()
                    .map_err(|e| ScxVoidError::GitCommandFailed {
                        command: "npm publish".to_string(),
                        reason: e.to_string(),
                    })?;
                if output.status.success() {
                    Ok(())
                } else {
                    Err(ScxVoidError::GitCommandFailed {
                        command: "npm publish".to_string(),
                        reason: format!("exit status {}", output.status),
                    })
                }
            }
        }
    }
}

/// 版本号确定前的公共检查：git 仓库、已有提交、工作区干净
pub fn common_preflight(cwd: &Path) -> Result<(), ScxVoidError> {
    if !git::is_git_repo(cwd) {
        return Err(ScxVoidError::NotAGitRepository);
    }
    if !git::has_commit(cwd) {
        return Err(ScxVoidError::GitCommandFailed {
            command: "git rev-parse --verify HEAD".to_string(),
            reason: "仓库尚无任何提交，请先完成初始提交".to_string(),
        });
    }
    if !git::is_clean(cwd)? {
        return Err(ScxVoidError::DirtyWorktree(git::status_porcelain(cwd)?));
    }
    Ok(())
}

pub fn execute_steps(steps: &[ReleaseStep], cwd: &Path, dry_run: bool) -> Result<(), ScxVoidError> {
    let total = steps.len();
    let mut completed: Vec<String> = Vec::new();
    for (i, step) in steps.iter().enumerate() {
        println!("[{}/{}] {}", i + 1, total, step.describe());
        if dry_run {
            completed.push(step.describe());
            continue;
        }
        match step.execute(cwd) {
            Ok(()) => completed.push(step.describe()),
            Err(e) => {
                return Err(ScxVoidError::ReleaseStepFailed {
                    step: step.describe(),
                    completed,
                    reason: e.to_string(),
                });
            }
        }
    }
    Ok(())
}
