use assert_cmd::Command;

/// setup 子命令应只含 devenv(frontend 已删除)
#[test]
fn setup_help_shows_devenv_only() {
    let output = Command::cargo_bin("scx-void")
        .unwrap()
        .args(["setup", "--help"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("devenv"), "帮助中应包含 devenv: {}", stdout);
    assert!(!stdout.contains("frontend"), "帮助中不应再包含 frontend");
}

/// 旧命令 setup frontend 应不再存在(clap 直接报未识别)
#[test]
fn setup_frontend_removed() {
    Command::cargo_bin("scx-void")
        .unwrap()
        .args(["setup", "frontend"])
        .assert()
        .failure();
}

/// devenv 帮助应说明分组选择流程
#[test]
fn devenv_help_describes_groups() {
    Command::cargo_bin("scx-void")
        .unwrap()
        .args(["setup", "devenv", "--help"])
        .assert()
        .success()
        .stdout(predicates::str::contains("搭建开发环境"));
}
