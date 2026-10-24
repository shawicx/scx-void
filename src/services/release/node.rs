use super::version;
use super::{rel_path, DetectedProject, ReleaseContext, ReleaseStep};
use crate::errors::ScxVoidError;
use std::path::Path;

fn check_npm() -> Result<(), ScxVoidError> {
    duct::cmd("npm", &["--version"])
        .read()
        .map(|_| ())
        .map_err(|_| ScxVoidError::ReleaseToolNotFound {
            tool: "npm".to_string(),
            hint: "请先安装 Node.js（含 npm）".to_string(),
        })
}

pub fn plan(
    root: &Path,
    project: &DetectedProject,
    ctx: &ReleaseContext,
) -> Result<Vec<ReleaseStep>, ScxVoidError> {
    let dir = project.rel_dir.as_str();
    let branch = super::git_precheck(root, ctx)?;
    if !ctx.no_publish {
        // 仅在本地执行 npm publish 时才需要这些检查；
        // 走 GitHub CI 发布的项目可能 private:true 或无本地 npm
        if version::package_is_private(&root.join(dir)) {
            return Err(ScxVoidError::PrivatePackage);
        }
        if !ctx.dry_run {
            check_npm()?;
        }
    }

    let mut steps = vec![ReleaseStep::BumpNodeVersion {
        dir: dir.to_string(),
        new_version: ctx.new_version.clone(),
    }];
    steps.extend(super::common_git_steps(
        vec![rel_path(dir, "package.json")],
        ctx,
        &branch,
    ));
    if !ctx.no_publish {
        steps.push(ReleaseStep::NpmPublish {
            dir: dir.to_string(),
        });
    }
    Ok(steps)
}
