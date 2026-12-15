use assert_cmd::Command;

/// 全局 --no-tui 参数应出现在 bench 帮助中（TUI 可禁用，回退问答模式）
#[test]
fn bench_help_shows_no_tui_flag() {
    Command::cargo_bin("scx-void")
        .unwrap()
        .args(["bench", "--help"])
        .assert()
        .success()
        .stdout(predicates::str::contains("--no-tui"));
}

/// 主帮助也应列出全局 --no-tui 参数
#[test]
fn main_help_shows_no_tui_flag() {
    Command::cargo_bin("scx-void")
        .unwrap()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicates::str::contains("--no-tui"));
}
