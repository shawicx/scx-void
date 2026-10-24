use super::version::parse_version_lenient;
use super::{DetectedProject, ReleaseContext, ReleaseStep};
use crate::errors::ScxVoidError;
use semver::Version;
use std::path::Path;

/// 定位目录下的 *.xcodeproj（存在多个时取字典序第一个），返回 project.pbxproj 相对路径
pub fn find_pbxproj(dir: &Path) -> Option<String> {
    let mut xcodeprojs: Vec<_> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && p.extension().map(|e| e == "xcodeproj").unwrap_or(false))
        .collect();
    xcodeprojs.sort();
    for p in xcodeprojs {
        if p.join("project.pbxproj").is_file() {
            let name = p.file_name()?.to_str()?;
            return Some(format!("{}/project.pbxproj", name));
        }
    }
    None
}

/// pbxproj 中 `KEY = value;` 赋值行定位（Debug/Release 等多个 build configuration
/// 均会出现），返回值在行内的偏移与原值
fn find_assignment(line: &str, key: &str) -> Option<(usize, usize, String)> {
    let bytes = line.as_bytes();
    let trimmed = line.trim_start();
    if !trimmed.starts_with(key) {
        return None;
    }
    let mut i = line.len() - trimmed.len() + key.len();
    if bytes.get(i).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_') {
        return None;
    }
    while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
        i += 1;
    }
    if bytes.get(i) != Some(&b'=') {
        return None;
    }
    i += 1;
    while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
        i += 1;
    }
    let start = i;
    let end = start + line[start..].find(';')?;
    let value = line[start..end].trim();
    Some((start, end, value.to_string()))
}

fn read_file(path: &Path) -> Result<String, ScxVoidError> {
    std::fs::read_to_string(path).map_err(|e| ScxVoidError::ManifestEditError {
        path: path.display().to_string(),
        reason: e.to_string(),
    })
}

/// 读取 MARKETING_VERSION；$(MARKETING_VERSION) 等变量引用无法自动改写，直接报错
pub fn read_version(pbxproj: &Path) -> Result<Version, ScxVoidError> {
    let content = read_file(pbxproj)?;
    let mut first: Option<String> = None;
    for line in content.lines() {
        if let Some((_, _, value)) = find_assignment(line, "MARKETING_VERSION") {
            if first.is_none() {
                first = Some(value.clone());
            }
            if value.starts_with('$') {
                return Err(ScxVoidError::ManifestEditError {
                    path: pbxproj.display().to_string(),
                    reason: format!(
                        "MARKETING_VERSION 为变量引用 '{}'，请改为字面量或手动发布",
                        value
                    ),
                });
            }
            if let Ok(v) = parse_version_lenient(&value) {
                return Ok(v);
            }
        }
    }
    let reason = match first {
        Some(v) => format!("MARKETING_VERSION '{}' 不是有效的版本号", v),
        None => "未找到 MARKETING_VERSION（需为字面量，如 MARKETING_VERSION = 1.2.3;）".to_string(),
    };
    Err(ScxVoidError::ManifestEditError {
        path: pbxproj.display().to_string(),
        reason,
    })
}

/// 更新全部 build configuration 的 MARKETING_VERSION，并把 CURRENT_PROJECT_VERSION 自增 1
pub fn write_version(pbxproj: &Path, new_version: &str) -> Result<(), ScxVoidError> {
    let content = read_file(pbxproj)?;
    let mut out: Vec<String> = Vec::new();
    let mut marketing_replaced = 0usize;
    let mut build_replaced = 0usize;
    for line in content.lines() {
        if let Some((start, end, _)) = find_assignment(line, "MARKETING_VERSION") {
            out.push(format!("{}{}{}", &line[..start], new_version, &line[end..]));
            marketing_replaced += 1;
            continue;
        }
        if let Some((start, end, raw)) = find_assignment(line, "CURRENT_PROJECT_VERSION") {
            if let Ok(n) = raw.parse::<u64>() {
                out.push(format!("{}{}{}", &line[..start], n + 1, &line[end..]));
                build_replaced += 1;
                continue;
            }
        }
        out.push(line.to_string());
    }
    if marketing_replaced == 0 {
        return Err(ScxVoidError::ManifestEditError {
            path: pbxproj.display().to_string(),
            reason: "未找到 MARKETING_VERSION（需为字面量，如 MARKETING_VERSION = 1.2.3;）".to_string(),
        });
    }
    println!(
        "  MARKETING_VERSION: {} 处配置已更新，CURRENT_PROJECT_VERSION: {} 处自增",
        marketing_replaced, build_replaced
    );

    let mut out = out.join("\n");
    if content.ends_with('\n') {
        out.push('\n');
    }
    std::fs::write(pbxproj, out).map_err(|e| ScxVoidError::ManifestEditError {
        path: pbxproj.display().to_string(),
        reason: e.to_string(),
    })
}

pub fn plan(
    root: &Path,
    project: &DetectedProject,
    ctx: &ReleaseContext,
) -> Result<Vec<ReleaseStep>, ScxVoidError> {
    let Some(file) = project.manifest.clone() else {
        return Err(ScxVoidError::ReleaseProjectNotDetected(format!(
            "Swift 项目 {} 未找到 *.xcodeproj/project.pbxproj",
            project.display_path()
        )));
    };
    let branch = super::git_precheck(root, ctx)?;
    let mut steps = vec![ReleaseStep::BumpSwiftVersion {
        file: file.clone(),
        new_version: ctx.new_version.clone(),
    }];
    steps.extend(super::common_git_steps(vec![file], ctx, &branch));
    Ok(steps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    const PBXPROJ: &str = "// !$*UTF8*$!\nbuildSettings = {\n\t\t\t\tMARKETING_VERSION = 1.2.3;\n\t\t\t\tCURRENT_PROJECT_VERSION = 5;\n};\nbuildSettings = {\n\t\t\t\tMARKETING_VERSION = 1.2.3;\n\t\t\t\tCURRENT_PROJECT_VERSION = 7;\n};\n";

    #[test]
    fn read_marketing_version() {
        let tmp = TempDir::new().unwrap();
        let f = tmp.path().join("project.pbxproj");
        std::fs::write(&f, PBXPROJ).unwrap();
        assert_eq!(read_version(&f).unwrap().to_string(), "1.2.3");
    }

    #[test]
    fn read_variable_reference_fails_with_hint() {
        let tmp = TempDir::new().unwrap();
        let f = tmp.path().join("project.pbxproj");
        std::fs::write(&f, "MARKETING_VERSION = $(MARKETING_VERSION);\n").unwrap();
        let err = read_version(&f).unwrap_err();
        assert!(err.to_string().contains("变量引用"), "{}", err);
    }

    #[test]
    fn read_missing_marketing_version_fails() {
        let tmp = TempDir::new().unwrap();
        let f = tmp.path().join("project.pbxproj");
        std::fs::write(&f, "CURRENT_PROJECT_VERSION = 5;\n").unwrap();
        let err = read_version(&f).unwrap_err();
        assert!(err.to_string().contains("MARKETING_VERSION"));
    }

    #[test]
    fn write_updates_all_configurations() {
        let tmp = TempDir::new().unwrap();
        let f = tmp.path().join("project.pbxproj");
        std::fs::write(&f, PBXPROJ).unwrap();

        write_version(&f, "1.3.0").unwrap();
        let out = std::fs::read_to_string(&f).unwrap();
        assert_eq!(out.matches("MARKETING_VERSION = 1.3.0;").count(), 2, "{}", out);
        assert!(out.contains("CURRENT_PROJECT_VERSION = 6;"), "{}", out);
        assert!(out.contains("CURRENT_PROJECT_VERSION = 8;"), "{}", out);
        assert!(out.starts_with("// !$*UTF8*$!"));
        assert!(out.ends_with("};\n"));
    }
}
