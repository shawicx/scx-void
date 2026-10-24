use super::version::parse_version_lenient;
use super::{DetectedProject, ReleaseContext, ReleaseStep};
use crate::errors::ScxVoidError;
use semver::Version;
use std::path::Path;

/// 在 Gradle 项目根（或其一级模块目录，如 app/）中定位声明了
/// com.android.application 的构建脚本，返回相对项目根的路径
pub fn find_android_build_file(project_dir: &Path) -> Option<String> {
    let mut candidates = vec![(project_dir.to_path_buf(), String::new())];
    if let Ok(entries) = std::fs::read_dir(project_dir) {
        let mut subs: Vec<_> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        subs.sort();
        candidates.extend(subs.into_iter().map(|p| {
            let name = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            (p, format!("{}/", name))
        }));
    }
    for (dir, prefix) in candidates {
        for name in ["build.gradle.kts", "build.gradle"] {
            let file = dir.join(name);
            if let Ok(content) = std::fs::read_to_string(&file) {
                if content.contains("com.android.application") {
                    return Some(format!("{}{}", prefix, name));
                }
            }
        }
    }
    None
}

/// 行内值定位：`(值起始偏移, 值结束偏移, 原值)`，用于原位替换
struct LineValue {
    start: usize,
    end: usize,
    raw: String,
}

/// 提取 `key = "value"`（Kotlin DSL）/ `key "value"`（Groovy DSL）形式的字符串值。
/// 同前缀键（如 versionNameSuffix）不匹配
fn find_string_value(line: &str, key: &str) -> Option<LineValue> {
    let bytes = line.as_bytes();
    let trimmed = line.trim_start();
    if !trimmed.starts_with(key) {
        return None;
    }
    let mut i = line.len() - trimmed.len() + key.len();
    if bytes.get(i).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_') {
        return None;
    }
    i = skip_ws(bytes, i);
    if bytes.get(i) == Some(&b'=') {
        i = skip_ws(bytes, i + 1);
    }
    if bytes.get(i) != Some(&b'"') {
        return None;
    }
    let start = i + 1;
    let end = start + line[start..].find('"')?;
    Some(LineValue {
        start,
        end,
        raw: line[start..end].to_string(),
    })
}

/// 提取 `key = 42` / `key 42` 形式的整数值
fn find_int_value(line: &str, key: &str) -> Option<LineValue> {
    let bytes = line.as_bytes();
    let trimmed = line.trim_start();
    if !trimmed.starts_with(key) {
        return None;
    }
    let mut i = line.len() - trimmed.len() + key.len();
    if bytes.get(i).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_') {
        return None;
    }
    i = skip_ws(bytes, i);
    if bytes.get(i) == Some(&b'=') {
        i = skip_ws(bytes, i + 1);
    }
    let start = i;
    let end = start
        + line[start..]
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(line.len() - start);
    if end == start {
        return None;
    }
    Some(LineValue {
        start,
        end,
        raw: line[start..end].to_string(),
    })
}

fn skip_ws(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
        i += 1;
    }
    i
}

fn read_file(path: &Path) -> Result<String, ScxVoidError> {
    std::fs::read_to_string(path).map_err(|e| ScxVoidError::ManifestEditError {
        path: path.display().to_string(),
        reason: e.to_string(),
    })
}

/// 读取应用模块的 versionName；Android 模板常见的 "1.0" 两段式按 1.0.0 解析
pub fn read_version(build_file: &Path) -> Result<Version, ScxVoidError> {
    let content = read_file(build_file)?;
    for line in content.lines() {
        if let Some(v) = find_string_value(line, "versionName") {
            return parse_version_lenient(&v.raw).map_err(|_| {
                ScxVoidError::ManifestEditError {
                    path: build_file.display().to_string(),
                    reason: format!("versionName '{}' 不是有效的版本号", v.raw),
                }
            });
        }
    }
    Err(ScxVoidError::ManifestEditError {
        path: build_file.display().to_string(),
        reason: "未找到 versionName（需为字面量，如 versionName = \"1.2.0\"）".to_string(),
    })
}

/// 更新 versionName，并把 versionCode 自增 1（Play Store 要求每次上传递增）
pub fn write_version(build_file: &Path, new_version: &str) -> Result<(), ScxVoidError> {
    let content = read_file(build_file)?;
    let mut out: Vec<String> = Vec::new();
    let mut name_replaced = false;
    let mut code_old: Option<u64> = None;
    for line in content.lines() {
        if !name_replaced {
            if let Some(v) = find_string_value(line, "versionName") {
                out.push(format!("{}{}{}", &line[..v.start], new_version, &line[v.end..]));
                name_replaced = true;
                continue;
            }
        }
        if code_old.is_none() {
            if let Some(v) = find_int_value(line, "versionCode") {
                if let Ok(n) = v.raw.parse::<u64>() {
                    out.push(format!("{}{}{}", &line[..v.start], n + 1, &line[v.end..]));
                    code_old = Some(n);
                    continue;
                }
            }
        }
        out.push(line.to_string());
    }
    if !name_replaced {
        return Err(ScxVoidError::ManifestEditError {
            path: build_file.display().to_string(),
            reason: "未找到 versionName（需为字面量，如 versionName = \"1.2.0\"）".to_string(),
        });
    }
    match code_old {
        Some(n) => println!("  versionCode: {} → {}", n, n + 1),
        None => println!("  提示: 未找到 versionCode，未自增"),
    }

    let mut out = out.join("\n");
    if content.ends_with('\n') {
        out.push('\n');
    }
    std::fs::write(build_file, out).map_err(|e| ScxVoidError::ManifestEditError {
        path: build_file.display().to_string(),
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
            "Android 项目 {} 未找到声明 com.android.application 的 build.gradle(.kts)",
            project.display_path()
        )));
    };
    let branch = super::git_precheck(root, ctx)?;
    let mut steps = vec![ReleaseStep::BumpAndroidVersion {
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

    #[test]
    fn read_kotlin_and_groovy_styles() {
        let tmp = TempDir::new().unwrap();
        let kts = tmp.path().join("build.gradle.kts");
        std::fs::write(&kts, "android {\n    defaultConfig {\n        versionCode = 7\n        versionName = \"1.2.3\"\n    }\n}\n").unwrap();
        assert_eq!(read_version(&kts).unwrap().to_string(), "1.2.3");

        let groovy = tmp.path().join("build.gradle");
        std::fs::write(&groovy, "android {\n    defaultConfig {\n        versionName \"2.0\"\n    }\n}\n").unwrap();
        // 两段式按 1.0.0 语义解析
        assert_eq!(read_version(&groovy).unwrap().to_string(), "2.0.0");
    }

    #[test]
    fn read_ignores_version_name_suffix() {
        let tmp = TempDir::new().unwrap();
        let f = tmp.path().join("build.gradle.kts");
        std::fs::write(&f, "android {\n    versionNameSuffix = \"-beta\"\n    versionName = \"1.0.0\"\n}\n").unwrap();
        assert_eq!(read_version(&f).unwrap().to_string(), "1.0.0");
    }

    #[test]
    fn read_missing_version_name_fails() {
        let tmp = TempDir::new().unwrap();
        let f = tmp.path().join("build.gradle.kts");
        std::fs::write(&f, "android {\n    compileSdk = 34\n}\n").unwrap();
        let err = read_version(&f).unwrap_err();
        assert!(err.to_string().contains("versionName"));
    }

    #[test]
    fn write_preserves_style_and_bumps_code() {
        let tmp = TempDir::new().unwrap();
        let kts = tmp.path().join("build.gradle.kts");
        std::fs::write(&kts, "android {\n    defaultConfig {\n        versionCode = 3\n        versionName = \"1.0\" // 版本名\n    }\n}\n").unwrap();

        write_version(&kts, "1.0.1").unwrap();
        let out = std::fs::read_to_string(&kts).unwrap();
        assert!(out.contains("versionCode = 4"), "versionCode 自增:\n{}", out);
        assert!(out.contains("versionName = \"1.0.1\" // 版本名"), "保留 4 空格缩进/等号/行尾注释:\n{}", out);
        assert!(out.ends_with("}\n"));

        let groovy = tmp.path().join("b.gradle");
        std::fs::write(&groovy, "android {\n  versionCode 9\n  versionName \"0.9.0\"\n}\n").unwrap();
        write_version(&groovy, "1.0.0").unwrap();
        let out = std::fs::read_to_string(&groovy).unwrap();
        assert!(out.contains("versionCode 10"), "Groovy 无等号写法:\n{}", out);
        assert!(out.contains("versionName \"1.0.0\""));
    }

    #[test]
    fn write_without_version_code_still_succeeds() {
        let tmp = TempDir::new().unwrap();
        let f = tmp.path().join("build.gradle.kts");
        std::fs::write(&f, "android {\n    versionName = \"1.0.0\"\n}\n").unwrap();
        write_version(&f, "1.0.1").unwrap();
        let out = std::fs::read_to_string(&f).unwrap();
        assert!(out.contains("versionName = \"1.0.1\""));
        assert!(!out.contains("versionCode"));
    }
}
