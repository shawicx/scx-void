use super::{rel_path, DetectedProject, ReleaseContext, ReleaseStep};
use crate::errors::ScxVoidError;
use std::path::Path;

pub fn plan(
    root: &Path,
    project: &DetectedProject,
    ctx: &ReleaseContext,
) -> Result<Vec<ReleaseStep>, ScxVoidError> {
    let dir = project.rel_dir.as_str();
    let project_dir = root.join(dir);
    for file in ["tauri.conf.json", "Cargo.toml"] {
        let path = project_dir.join("src-tauri").join(file);
        if !path.exists() {
            return Err(ScxVoidError::ReleaseProjectNotDetected(format!(
                "Tauri 项目缺少 {}",
                path.display()
            )));
        }
    }

    let branch = super::git_precheck(root, ctx)?;
    let mut steps = vec![ReleaseStep::BumpTauriVersion {
        dir: dir.to_string(),
        new_version: ctx.new_version.clone(),
    }];
    steps.extend(super::common_git_steps(
        vec![
            rel_path(dir, "package.json"),
            rel_path(dir, "src-tauri/tauri.conf.json"),
            rel_path(dir, "src-tauri/Cargo.toml"),
        ],
        ctx,
        &branch,
    ));
    Ok(steps)
}
