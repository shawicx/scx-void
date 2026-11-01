use assert_cmd::Command;
use std::fs;
use std::path::Path;
use std::process::Command as StdCommand;
use tempfile::TempDir;

fn create_cmd() -> Command {
    Command::cargo_bin("scx-void").unwrap()
}

/// 为 release 内部执行的 `git commit` 提供身份（子进程继承环境变量，
/// 避免污染全局 git 配置；并行测试写入相同值是安全的）
fn setup_git_identity() {
    std::env::set_var("GIT_AUTHOR_NAME", "test");
    std::env::set_var("GIT_AUTHOR_EMAIL", "test@example.com");
    std::env::set_var("GIT_COMMITTER_NAME", "test");
    std::env::set_var("GIT_COMMITTER_EMAIL", "test@example.com");
}

fn run_git(dir: &Path, args: &[&str]) {
    setup_git_identity();
    let out = StdCommand::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
}

/// 构造一个带 package.json 的干净 git 仓库
fn make_node_repo() -> TempDir {
    let tmp = TempDir::new().unwrap();
    fs::write(
        tmp.path().join("package.json"),
        "{\n  \"name\": \"demo-cli\",\n  \"version\": \"0.1.0\",\n  \"bin\": { \"demo\": \"./bin.js\" }\n}\n",
    )
    .unwrap();
    run_git(tmp.path(), &["init"]);
    run_git(tmp.path(), &["add", "."]);
    run_git(tmp.path(), &["commit", "-m", "init"]);
    tmp
}

#[test]
fn test_release_dry_run_prints_steps_without_changes() {
    let tmp = make_node_repo();

    let output = create_cmd()
        .current_dir(tmp.path())
        .args(["release", "--patch", "--dry-run"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Node.js CLI"), "应检测出 Node 类型:\n{}", stdout);
    assert!(stdout.contains("0.1.0 → 0.1.1"), "应展示版本变化:\n{}", stdout);
    assert!(stdout.contains("git commit -m \"chore: release v0.1.1\""));
    assert!(stdout.contains("git tag v0.1.1"));
    assert!(stdout.contains("npm publish"));
    assert!(stdout.contains("[dry-run]"), "应有 dry-run 标识:\n{}", stdout);

    // 文件与 git 状态未被修改
    let pkg = fs::read_to_string(tmp.path().join("package.json")).unwrap();
    assert!(pkg.contains("\"version\": \"0.1.0\""));
    let tags = StdCommand::new("git")
        .args(["tag", "-l"])
        .current_dir(tmp.path())
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&tags.stdout).trim().is_empty());
}

#[test]
fn test_release_fails_outside_git_repo() {
    let tmp = TempDir::new().unwrap();
    fs::write(
        tmp.path().join("package.json"),
        "{\n  \"name\": \"demo\",\n  \"version\": \"1.0.0\"\n}\n",
    )
    .unwrap();

    let output = create_cmd()
        .current_dir(tmp.path())
        .args(["release", "--patch", "--yes"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("不是 git 仓库"));
}

#[test]
fn test_release_fails_on_dirty_worktree() {
    let tmp = make_node_repo();
    fs::write(tmp.path().join("dirty.txt"), "uncommitted").unwrap();

    let output = create_cmd()
        .current_dir(tmp.path())
        .args(["release", "--patch", "--yes"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("未提交改动"));
}

#[test]
fn test_release_full_local_path_bumps_commits_and_tags() {
    let tmp = make_node_repo();

    let mut cmd = create_cmd();
    cmd.current_dir(tmp.path())
        .args([
            "release",
            "--minor",
            "--yes",
            "--no-push",
            "--no-publish",
        ])
        .assert()
        .success();
    let pkg = fs::read_to_string(tmp.path().join("package.json")).unwrap();
    assert!(pkg.contains("\"version\": \"0.2.0\""));
    // 键序保持
    assert!(pkg.find("\"name\"").unwrap() < pkg.find("\"version\"").unwrap());

    // commit 与 tag 已创建
    let log = StdCommand::new("git")
        .args(["log", "-1", "--pretty=%s"])
        .current_dir(tmp.path())
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&log.stdout).trim(), "chore: release v0.2.0");

    let tags = StdCommand::new("git")
        .args(["tag", "-l"])
        .current_dir(tmp.path())
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&tags.stdout).trim(), "v0.2.0");
}

#[test]
fn test_release_fails_when_tag_exists() {
    let tmp = make_node_repo();
    run_git(tmp.path(), &["tag", "v0.2.0"]);

    let output = create_cmd()
        .current_dir(tmp.path())
        .args(["release", "--minor", "--yes", "--no-push", "--no-publish"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("v0.2.0' 已存在"));
}

#[test]
fn test_release_type_tauri_not_found_in_node_repo() {
    let tmp = make_node_repo();

    // --type 按扫描结果过滤，node 仓库中没有 Tauri 项目
    let output = create_cmd()
        .current_dir(tmp.path())
        .args(["release", "--type", "tauri", "--patch", "--yes", "--dry-run"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("未找到类型为 Tauri V2 的项目"));
}

#[test]
fn test_release_invalid_type_value() {
    let tmp = make_node_repo();

    let output = create_cmd()
        .current_dir(tmp.path())
        .args(["release", "--type", "flutter", "--patch", "--dry-run"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--type 'flutter' 无效"));
}

#[test]
fn test_release_publish_and_no_publish_are_mutually_exclusive() {
    let tmp = make_node_repo();

    let output = create_cmd()
        .current_dir(tmp.path())
        .args(["release", "--patch", "--dry-run", "--publish", "--no-publish"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--publish"));
}

#[test]
fn test_release_no_publish_skips_npm_publish_step() {
    let tmp = make_node_repo();

    let output = create_cmd()
        .current_dir(tmp.path())
        .args(["release", "--patch", "--dry-run", "--no-publish"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("npm publish"), "应无 npm publish 步骤:\n{}", stdout);
    assert!(stdout.contains("git tag v0.1.1"));
}

#[test]
fn test_release_private_package_allowed_when_no_publish() {
    let tmp = TempDir::new().unwrap();
    fs::write(
        tmp.path().join("package.json"),
        "{\n  \"name\": \"demo\",\n  \"version\": \"1.0.0\",\n  \"private\": true\n}\n",
    )
    .unwrap();
    run_git(tmp.path(), &["init"]);
    run_git(tmp.path(), &["add", "."]);
    run_git(tmp.path(), &["commit", "-m", "init"]);

    // private:true 且不发布 npm（CI 发布场景）→ 放行
    let output = create_cmd()
        .current_dir(tmp.path())
        .args(["release", "--patch", "--dry-run", "--no-publish", "--no-push"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("1.0.0 → 1.0.1"));

    // private:true 且要发布（dry-run 默认走发布分支）→ 仍拦截
    let output = create_cmd()
        .current_dir(tmp.path())
        .args(["release", "--patch", "--dry-run"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("private"));
}

#[test]
fn test_release_tauri_dry_run_syncs_three_files_plan() {
    let tmp = make_node_repo();
    let src_tauri = tmp.path().join("src-tauri");
    fs::create_dir_all(&src_tauri).unwrap();
    fs::write(
        src_tauri.join("tauri.conf.json"),
        "{\n  \"productName\": \"demo\",\n  \"version\": \"0.1.0\"\n}\n",
    )
    .unwrap();
    fs::write(
        src_tauri.join("Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    run_git(tmp.path(), &["add", "."]);
    run_git(tmp.path(), &["commit", "-m", "add tauri"]);

    let output = create_cmd()
        .current_dir(tmp.path())
        .args(["release", "--patch", "--dry-run", "--no-push"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Tauri V2"), "应检测出 Tauri 类型:\n{}", stdout);
    assert!(stdout.contains("同步更新 package.json / tauri.conf.json / Cargo.toml"));
    assert!(!stdout.contains("npm publish"), "Tauri 流程不应包含 npm publish");

    // dry-run 未改文件
    let conf = fs::read_to_string(src_tauri.join("tauri.conf.json")).unwrap();
    assert!(conf.contains("\"version\": \"0.1.0\""));
}

/// pnpm workspace 单仓库：根 package.json + packages/cli（Node CLI）+ apps/desktop（Tauri）
fn make_monorepo() -> TempDir {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    fs::write(root.join("pnpm-workspace.yaml"), "packages:\n  - packages/*\n").unwrap();
    fs::write(
        root.join("package.json"),
        "{\n  \"name\": \"mono\",\n  \"version\": \"0.0.0\",\n  \"private\": true,\n  \"workspaces\": [\"packages/*\"]\n}\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("packages/cli")).unwrap();
    fs::write(
        root.join("packages/cli/package.json"),
        "{\n  \"name\": \"demo-cli\",\n  \"version\": \"0.1.0\",\n  \"bin\": { \"demo\": \"./bin.js\" }\n}\n",
    )
    .unwrap();
    let src_tauri = root.join("apps/desktop/src-tauri");
    fs::create_dir_all(&src_tauri).unwrap();
    fs::write(
        root.join("apps/desktop/package.json"),
        "{\n  \"name\": \"demo-desktop\",\n  \"version\": \"0.1.0\"\n}\n",
    )
    .unwrap();
    fs::write(
        src_tauri.join("tauri.conf.json"),
        "{\n  \"productName\": \"demo\",\n  \"version\": \"0.1.0\"\n}\n",
    )
    .unwrap();
    fs::write(
        src_tauri.join("Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    run_git(root, &["init"]);
    run_git(root, &["add", "."]);
    run_git(root, &["commit", "-m", "init"]);
    tmp
}

fn git_out(dir: &Path, args: &[&str]) -> String {
    setup_git_identity();
    let out = StdCommand::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn test_release_monorepo_requires_choice_when_ambiguous() {
    let tmp = make_monorepo();

    // 仓库根有多个项目且无法交互（--dry-run）时应报错并列出候选
    let output = create_cmd()
        .current_dir(tmp.path())
        .args(["release", "--patch", "--dry-run"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--path"), "应提示用 --path 指定:\n{}", stderr);
    assert!(stderr.contains("packages/cli"), "应列出候选项目:\n{}", stderr);
}

#[test]
fn test_release_monorepo_path_selects_cli_subproject() {
    let tmp = make_monorepo();

    create_cmd()
        .current_dir(tmp.path())
        .args([
            "release",
            "--path",
            "packages/cli",
            "--patch",
            "--yes",
            "--no-push",
            "--no-publish",
        ])
        .assert()
        .success();

    // 只改动子项目，tag 带目录名前缀
    let cli_pkg = fs::read_to_string(tmp.path().join("packages/cli/package.json")).unwrap();
    assert!(cli_pkg.contains("\"version\": \"0.1.1\""));
    let root_pkg = fs::read_to_string(tmp.path().join("package.json")).unwrap();
    assert!(root_pkg.contains("\"version\": \"0.0.0\""), "workspace 根不应被改动");
    assert_eq!(git_out(tmp.path(), &["log", "-1", "--pretty=%s"]), "chore: release cli-v0.1.1");
    assert_eq!(git_out(tmp.path(), &["tag", "-l"]), "cli-v0.1.1");
}

#[test]
fn test_release_monorepo_auto_selects_project_under_cwd() {
    let tmp = make_monorepo();

    // 在子项目目录内执行时直接选中该项目
    create_cmd()
        .current_dir(tmp.path().join("packages/cli"))
        .args(["release", "--patch", "--yes", "--no-push", "--no-publish"])
        .assert()
        .success();

    let cli_pkg = fs::read_to_string(tmp.path().join("packages/cli/package.json")).unwrap();
    assert!(cli_pkg.contains("\"version\": \"0.1.1\""));
    assert_eq!(git_out(tmp.path(), &["tag", "-l"]), "cli-v0.1.1");
}

#[test]
fn test_release_monorepo_tauri_subproject_dry_run() {
    let tmp = make_monorepo();

    let output = create_cmd()
        .current_dir(tmp.path())
        .args(["release", "--type", "tauri", "--patch", "--dry-run", "--no-push"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("apps/desktop"), "应显示子项目路径:\n{}", stdout);
    assert!(stdout.contains("desktop-v0.1.1"), "tag 应带项目前缀:\n{}", stdout);
    assert!(stdout.contains("同步更新 apps/desktop 下 package.json"));

    // dry-run 未改文件
    let conf = fs::read_to_string(tmp.path().join("apps/desktop/src-tauri/tauri.conf.json")).unwrap();
    assert!(conf.contains("\"version\": \"0.1.0\""));
}

/// Kotlin Android App 子项目（settings.gradle.kts + app 模块）
fn make_android_monorepo() -> TempDir {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join("android/app")).unwrap();
    fs::write(
        root.join("android/settings.gradle.kts"),
        "pluginManagement {}\ninclude(\":app\")\n",
    )
    .unwrap();
    fs::write(
        root.join("android/app/build.gradle.kts"),
        "plugins {\n    id(\"com.android.application\")\n}\nandroid {\n    defaultConfig {\n        versionCode = 3\n        versionName = \"1.0\"\n    }\n}\n",
    )
    .unwrap();
    run_git(root, &["init"]);
    run_git(root, &["add", "."]);
    run_git(root, &["commit", "-m", "init"]);
    tmp
}

#[test]
fn test_release_android_subproject_full_run() {
    let tmp = make_android_monorepo();

    create_cmd()
        .current_dir(tmp.path())
        .args(["release", "--type", "android", "--patch", "--yes", "--no-push"])
        .assert()
        .success();

    let gradle = fs::read_to_string(tmp.path().join("android/app/build.gradle.kts")).unwrap();
    assert!(gradle.contains("versionName = \"1.0.1\""), "versionName 递增:\n{}", gradle);
    assert!(gradle.contains("versionCode = 4"), "versionCode 自增:\n{}", gradle);
    assert!(gradle.contains("id(\"com.android.application\")"), "其余内容保持不变");

    assert_eq!(git_out(tmp.path(), &["log", "-1", "--pretty=%s"]), "chore: release android-v1.0.1");
    assert_eq!(git_out(tmp.path(), &["tag", "-l"]), "android-v1.0.1");
}

#[test]
fn test_release_android_type_alias_kotlin() {
    let tmp = make_android_monorepo();

    let output = create_cmd()
        .current_dir(tmp.path())
        .args(["release", "--type", "kotlin", "--patch", "--dry-run", "--no-push"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Android (Kotlin)"), "{}", stdout);
    assert!(stdout.contains("android-v1.0.1"), "{}", stdout);
}

/// Swift macOS App 子项目（*.xcodeproj/project.pbxproj，Debug/Release 两份配置）
fn make_swift_monorepo() -> TempDir {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let pbxproj = root.join("MacApp/MyApp.xcodeproj");
    fs::create_dir_all(&pbxproj).unwrap();
    fs::write(
        pbxproj.join("project.pbxproj"),
        "// !$*UTF8*$!\nbuildSettings = {\n\t\t\t\tMARKETING_VERSION = 1.2.3;\n\t\t\t\tCURRENT_PROJECT_VERSION = 5;\n};\nbuildSettings = {\n\t\t\t\tMARKETING_VERSION = 1.2.3;\n\t\t\t\tCURRENT_PROJECT_VERSION = 7;\n};\n",
    )
    .unwrap();
    run_git(root, &["init"]);
    run_git(root, &["add", "."]);
    run_git(root, &["commit", "-m", "init"]);
    tmp
}

#[test]
fn test_release_swift_subproject_full_run() {
    let tmp = make_swift_monorepo();

    create_cmd()
        .current_dir(tmp.path())
        .args(["release", "--path", "MacApp", "--minor", "--yes", "--no-push"])
        .assert()
        .success();

    let out = fs::read_to_string(tmp.path().join("MacApp/MyApp.xcodeproj/project.pbxproj")).unwrap();
    assert_eq!(out.matches("MARKETING_VERSION = 1.3.0;").count(), 2, "两份配置均更新:\n{}", out);
    assert!(out.contains("CURRENT_PROJECT_VERSION = 6;"), "构建号各自自增:\n{}", out);
    assert!(out.contains("CURRENT_PROJECT_VERSION = 8;"), "{}", out);

    assert_eq!(git_out(tmp.path(), &["log", "-1", "--pretty=%s"]), "chore: release MacApp-v1.3.0");
    assert_eq!(git_out(tmp.path(), &["tag", "-l"]), "MacApp-v1.3.0");
}

#[test]
fn test_release_path_outside_repo_fails() {
    let tmp = make_monorepo();

    let output = create_cmd()
        .current_dir(tmp.path())
        .args(["release", "--path", "../../elsewhere", "--patch", "--dry-run"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("不在仓库内"));
}

/// 单包 pnpm 仓库：根 package.json + pnpm-workspace.yaml + tests/fixtures 假项目。
/// 假项目不应被扫描为发布目标（曾导致误选 fixture 并报"缺少 version 字段"）
#[test]
fn test_release_ignores_fixture_and_selects_root_package() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    fs::write(root.join("pnpm-workspace.yaml"), "packages: []\n").unwrap();
    fs::write(
        root.join("package.json"),
        "{\n  \"name\": \"app\",\n  \"version\": \"0.2.2\",\n  \"bin\": { \"app\": \"./bin.js\" }\n}\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("tests/fixtures/sample-project")).unwrap();
    fs::write(
        root.join("tests/fixtures/sample-project/package.json"),
        "{\n  \"name\": \"sample-project\"\n}\n",
    )
    .unwrap();
    run_git(root, &["init"]);
    run_git(root, &["add", "."]);
    run_git(root, &["commit", "-m", "init"]);

    let output = create_cmd()
        .current_dir(root)
        .args(["release", "--no-publish", "--patch", "--dry-run"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("目标项目: Node.js CLI（.）"),
        "应选中根包而非 fixture:\n{}",
        stdout
    );
    assert!(stdout.contains("0.2.2 → 0.2.3"), "{}", stdout);
}
