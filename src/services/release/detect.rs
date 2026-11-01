use super::rel_path;
use crate::errors::ScxVoidError;
use semver::Version;
use std::path::{Path, PathBuf};

/// 子目录扫描深度上限（仓库根为第 0 层）
const MAX_SCAN_DEPTH: usize = 3;

/// 扫描时跳过的依赖/构建产物目录（隐藏目录一律跳过）
const SKIP_DIRS: &[&str] = &[
    "node_modules",
    "target",
    "build",
    "dist",
    "out",
    "vendor",
    "coverage",
    "Pods",
    "DerivedData",
];

/// 测试与示例类目录：其中的 package.json 等多为 fixture，不作为可发布项目
const NON_PROJECT_DIRS: &[&str] = &[
    "tests",
    "test",
    "__tests__",
    "spec",
    "e2e",
    "fixtures",
    "examples",
    "docs",
];

fn is_skipped_dir(name: &str) -> bool {
    name.starts_with('.')
        || SKIP_DIRS
            .iter()
            .chain(NON_PROJECT_DIRS)
            .any(|s| s.eq_ignore_ascii_case(name))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectKind {
    Node,
    Tauri,
    Android,
    Swift,
}

impl ProjectKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Node => "Node.js CLI",
            Self::Tauri => "Tauri V2",
            Self::Android => "Android (Kotlin)",
            Self::Swift => "macOS (Swift)",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "node" | "nodejs" | "ts-cli" => Some(Self::Node),
            "tauri" => Some(Self::Tauri),
            "android" | "kotlin" => Some(Self::Android),
            "swift" | "macos" => Some(Self::Swift),
            _ => None,
        }
    }
}

/// 扫描发现的可发布项目。rel_dir 相对仓库根（根项目为 "."）；
/// manifest 为版本所在文件（相对仓库根）：Android 为应用模块构建脚本，Swift 为 project.pbxproj
#[derive(Debug, Clone)]
pub struct DetectedProject {
    pub kind: ProjectKind,
    pub rel_dir: String,
    pub manifest: Option<String>,
}

impl DetectedProject {
    pub fn display_path(&self) -> String {
        if self.rel_dir == "." {
            ".".to_string()
        } else {
            self.rel_dir.clone()
        }
    }

    /// 子项目用所在目录名作 tag 前缀（desktop-v1.2.0），避免多项目抢同一个 v* tag；
    /// 根项目保持 v1.2.0 不变
    pub fn tag_for(&self, version: &Version) -> String {
        if self.rel_dir == "." {
            format!("v{}", version)
        } else {
            let dir_name = Path::new(&self.rel_dir)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(&self.rel_dir);
            format!("{}-v{}", dir_name, version)
        }
    }
}

/// 扫描仓库内全部可发布项目（根目录 + 子目录，按目录顺序稳定排列）
pub fn scan_projects(root: &Path) -> Result<Vec<DetectedProject>, ScxVoidError> {
    let mut projects = Vec::new();
    scan_dir(root, root, 0, &mut projects)?;
    // workspace 根自身不算发布项目（pnpm-workspace.yaml / workspaces 字段等标记）
    if projects.len() > 1 && is_workspace_root(root) {
        projects.retain(|p| !(p.rel_dir == "." && p.kind == ProjectKind::Node));
    }
    projects.sort_by(|a, b| a.rel_dir.cmp(&b.rel_dir));
    Ok(projects)
}

fn scan_dir(
    root: &Path,
    dir: &Path,
    depth: usize,
    out: &mut Vec<DetectedProject>,
) -> Result<(), ScxVoidError> {
    if let Some(project) = detect_project_in(root, dir) {
        out.push(project);
        // 项目目录内部不再下钻；根目录例外（根项目旁可能还有 packages/* 子项目）
        if depth > 0 {
            return Ok(());
        }
    }
    if depth >= MAX_SCAN_DEPTH {
        return Ok(());
    }
    let entries = std::fs::read_dir(dir)
        .map_err(|e| ScxVoidError::GeneralError(format!("扫描目录 {} 失败: {}", dir.display(), e)))?;
    let mut subdirs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    subdirs.sort();
    for path in subdirs {
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if is_skipped_dir(name) {
            continue;
        }
        scan_dir(root, &path, depth + 1, out)?;
    }
    Ok(())
}

/// 单个目录内的项目识别，按标记文件的特异性从高到低
fn detect_project_in(root: &Path, dir: &Path) -> Option<DetectedProject> {
    let rel_dir = rel_dir_of(root, dir);
    if dir.join("src-tauri").join("tauri.conf.json").exists() {
        return Some(DetectedProject {
            kind: ProjectKind::Tauri,
            rel_dir,
            manifest: None,
        });
    }
    if dir.join("settings.gradle.kts").is_file() || dir.join("settings.gradle").is_file() {
        if let Some(module) = super::android::find_android_build_file(dir) {
            return Some(DetectedProject {
                kind: ProjectKind::Android,
                manifest: Some(rel_path(&rel_dir, &module)),
                rel_dir,
            });
        }
    }
    if let Some(pbxproj) = super::swift::find_pbxproj(dir) {
        return Some(DetectedProject {
            kind: ProjectKind::Swift,
            manifest: Some(rel_path(&rel_dir, &pbxproj)),
            rel_dir,
        });
    }
    if dir.join("package.json").exists() {
        return Some(DetectedProject {
            kind: ProjectKind::Node,
            rel_dir,
            manifest: None,
        });
    }
    None
}

fn rel_dir_of(root: &Path, dir: &Path) -> String {
    match dir.strip_prefix(root) {
        Ok(rel) if rel.as_os_str().is_empty() => ".".to_string(),
        Ok(rel) => rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/"),
        Err(_) => ".".to_string(),
    }
}

fn is_workspace_root(root: &Path) -> bool {
    ["pnpm-workspace.yaml", "lerna.json", "turbo.json", "nx.json"]
        .iter()
        .any(|f| root.join(f).is_file())
        || std::fs::read_to_string(root.join("package.json"))
            .ok()
            .and_then(|c| serde_json::from_str::<serde_json::Value>(&c).ok())
            .and_then(|j| j.get("workspaces").cloned())
            .map(|w| !w.is_null())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn write(path: &Path, content: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    #[test]
    fn parse_kind_aliases() {
        assert_eq!(ProjectKind::parse("node"), Some(ProjectKind::Node));
        assert_eq!(ProjectKind::parse("NodeJS"), Some(ProjectKind::Node));
        assert_eq!(ProjectKind::parse("ts-cli"), Some(ProjectKind::Node));
        assert_eq!(ProjectKind::parse("tauri"), Some(ProjectKind::Tauri));
        assert_eq!(ProjectKind::parse("kotlin"), Some(ProjectKind::Android));
        assert_eq!(ProjectKind::parse("android"), Some(ProjectKind::Android));
        assert_eq!(ProjectKind::parse("macos"), Some(ProjectKind::Swift));
        assert_eq!(ProjectKind::parse("flutter"), None);
    }

    #[test]
    fn tag_for_root_and_subproject() {
        let v = Version::parse("1.2.3").unwrap();
        let root = DetectedProject {
            kind: ProjectKind::Node,
            rel_dir: ".".to_string(),
            manifest: None,
        };
        assert_eq!(root.tag_for(&v), "v1.2.3");
        let sub = DetectedProject {
            kind: ProjectKind::Tauri,
            rel_dir: "apps/desktop".to_string(),
            manifest: None,
        };
        assert_eq!(sub.tag_for(&v), "desktop-v1.2.3");
    }

    #[test]
    fn scan_single_root_project() {
        let tmp = TempDir::new().unwrap();
        write(&tmp.path().join("package.json"), "{\"version\":\"0.1.0\"}");
        let projects = scan_projects(tmp.path()).unwrap();
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].kind, ProjectKind::Node);
        assert_eq!(projects[0].rel_dir, ".");
    }

    #[test]
    fn scan_monorepo_finds_subprojects_and_skips_workspace_root() {
        let tmp = TempDir::new().unwrap();
        write(&tmp.path().join("pnpm-workspace.yaml"), "packages:\n  - packages/*\n");
        write(
            &tmp.path().join("package.json"),
            "{\"name\":\"mono\",\"version\":\"0.0.0\",\"workspaces\":[\"packages/*\"]}",
        );
        write(
            &tmp.path().join("packages/cli/package.json"),
            "{\"name\":\"cli\",\"version\":\"0.1.0\"}",
        );
        write(
            &tmp.path().join("packages/web/package.json"),
            "{\"name\":\"web\",\"version\":\"0.1.0\"}",
        );
        write(
            &tmp.path().join("apps/desktop/src-tauri/tauri.conf.json"),
            "{\"version\":\"0.1.0\"}",
        );
        // node_modules 内的 package.json 不应被识别
        write(
            &tmp.path().join("packages/web/node_modules/dep/package.json"),
            "{\"version\":\"9.9.9\"}",
        );

        let projects = scan_projects(tmp.path()).unwrap();
        let summary: Vec<String> = projects
            .iter()
            .map(|p| format!("{:?}:{}", p.kind, p.rel_dir))
            .collect();
        assert_eq!(
            summary,
            vec![
                "Tauri:apps/desktop".to_string(),
                "Node:packages/cli".to_string(),
                "Node:packages/web".to_string(),
            ],
        );
    }

    #[test]
    fn scan_android_and_swift_subprojects() {
        let tmp = TempDir::new().unwrap();
        write(
            &tmp.path().join("android/settings.gradle.kts"),
            "include(\":app\")\n",
        );
        write(
            &tmp.path().join("android/app/build.gradle.kts"),
            "plugins { id(\"com.android.application\") }\nandroid { defaultConfig { versionName = \"1.0\" } }\n",
        );
        write(
            &tmp.path().join("MacApp/MyApp.xcodeproj/project.pbxproj"),
            "MARKETING_VERSION = 1.2.3;\n",
        );

        let projects = scan_projects(tmp.path()).unwrap();
        assert_eq!(projects.len(), 2);
        let android = projects.iter().find(|p| p.kind == ProjectKind::Android).unwrap();
        assert_eq!(android.rel_dir, "android");
        assert_eq!(android.manifest.as_deref(), Some("android/app/build.gradle.kts"));
        let swift = projects.iter().find(|p| p.kind == ProjectKind::Swift).unwrap();
        assert_eq!(swift.rel_dir, "MacApp");
        assert_eq!(
            swift.manifest.as_deref(),
            Some("MacApp/MyApp.xcodeproj/project.pbxproj")
        );
    }

    #[test]
    fn scan_ignores_test_fixture_projects() {
        let tmp = TempDir::new().unwrap();
        // 单包仓库：根 package.json + pnpm-workspace.yaml，tests/fixtures 下有缺少
        // version 字段的假项目（曾导致真根包被 workspace 规则剔除、fixture 被误选）
        write(&tmp.path().join("pnpm-workspace.yaml"), "packages:\n  - tests/fixtures/*\n");
        write(
            &tmp.path().join("package.json"),
            "{\"name\":\"app\",\"version\":\"0.2.2\"}",
        );
        write(
            &tmp.path().join("tests/fixtures/sample-project/package.json"),
            "{\"name\":\"sample-project\"}",
        );
        write(
            &tmp.path().join("examples/demo/package.json"),
            "{\"name\":\"demo\",\"version\":\"1.0.0\"}",
        );
        write(
            &tmp.path().join("docs/site/package.json"),
            "{\"name\":\"site\",\"version\":\"1.0.0\"}",
        );

        let projects = scan_projects(tmp.path()).unwrap();
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].kind, ProjectKind::Node);
        assert_eq!(projects[0].rel_dir, ".");
    }

    #[test]
    fn scan_gradle_without_android_application_is_not_project() {
        let tmp = TempDir::new().unwrap();
        write(&tmp.path().join("server/settings.gradle"), "include(\":app\")\n");
        write(
            &tmp.path().join("server/app/build.gradle"),
            "plugins { id 'com.android.library' }\n",
        );
        assert!(scan_projects(tmp.path()).unwrap().is_empty());
    }
}
