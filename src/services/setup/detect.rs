//! 检测与命令定位辅助。
//!
//! 安装检测(`X --version`)与安装命令的绝对路径解析都集中在这里,供各
//! 安装器复用;候选目录覆盖"同一次运行内新装的命令不在 PATH"的场景
//! (子进程无法修改父进程环境)。

use std::path::{Path, PathBuf};

/// 用户主目录
pub fn home_dir() -> Option<PathBuf> {
    dirs::home_dir()
}

/// 运行命令并返回合并 stderr 的输出(去除首尾空白;空输出返回 None)。
///
/// 检测命令一律合并 stderr:一是 `java -version` 等把版本信息输出到
/// stderr;二是检测在 TUI 运行期间执行,stderr 若直通终端会使终端滚动,
/// 破坏 inline 视口已绘制的帧内容(表现为帧堆叠/花屏)。
pub fn run_capture(bin: &str, args: &[&str]) -> Option<String> {
    run_capture_path(Path::new(bin), args)
}

/// [`run_capture`] 的路径版本(命令可能在本运行内新装,不在 PATH 上)。
///
/// 注意 duct 的语义差异:`&str` 命令名会做 PATH 查找,`&Path` 会被当作
/// 字面路径(无分隔符的裸名相对当前目录,必然失败)。因此这里对裸命令
/// 名转回 `String` 走 PATH 查找,含分隔符的路径才按字面路径执行。
pub fn run_capture_path(bin: &Path, args: &[&str]) -> Option<String> {
    let is_bare_name = bin
        .parent()
        .is_none_or(|parent| parent.as_os_str().is_empty());
    let expr = if is_bare_name {
        duct::cmd(bin.to_string_lossy().to_string(), args)
    } else {
        duct::cmd(bin, args)
    };
    let out = expr.stderr_to_stdout().read().ok()?;
    let trimmed = out.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn exe_variants(name: &str) -> Vec<String> {
    #[cfg(windows)]
    {
        vec![
            format!("{}.exe", name),
            format!("{}.cmd", name),
            name.to_string(),
        ]
    }
    #[cfg(not(windows))]
    {
        vec![name.to_string()]
    }
}

fn is_executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path)
            .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
    #[cfg(windows)]
    {
        path.is_file()
    }
}

/// 在 PATH 与候选目录中定位可执行文件,返回绝对路径。
pub fn resolve_bin(name: &str, extra_dirs: &[PathBuf]) -> Option<PathBuf> {
    let variants = exe_variants(name);
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for exe in &variants {
                let candidate = dir.join(exe);
                if is_executable(&candidate) {
                    return Some(candidate);
                }
            }
        }
    }
    for dir in extra_dirs {
        for exe in &variants {
            let candidate = dir.join(exe);
            if is_executable(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

/// Homebrew 的候选安装目录(Apple Silicon / Intel)
pub fn brew_candidate_dirs() -> Vec<PathBuf> {
    vec![
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
    ]
}

/// 定位 brew(优先 PATH,再查候选目录)
pub fn resolve_brew() -> Option<PathBuf> {
    resolve_bin("brew", &brew_candidate_dirs())
}

/// 常用候选目录:brew bin、winget 链接目录、~/.local/bin
pub fn standard_candidate_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(target_os = "macos")]
    {
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
        dirs.push(PathBuf::from("/usr/local/bin"));
    }
    #[cfg(target_os = "windows")]
    {
        dirs.push(winget_links_dir());
    }
    if let Some(home) = home_dir() {
        dirs.push(home.join(".local").join("bin"));
    }
    dirs
}

/// winget 包的命令链接目录(fnm 等经 winget 安装后落在这里,当前进程
/// PATH 不含该目录)
#[cfg(target_os = "windows")]
pub fn winget_links_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|d| d.join("Microsoft").join("WinGet").join("Links"))
        .unwrap_or_else(|| {
            home_dir()
                .unwrap_or_default()
                .join("AppData")
                .join("Local")
                .join("Microsoft")
                .join("WinGet")
                .join("Links")
        })
}

/// fnm 二进制的候选目录(brew / 官方脚本安装目录 / winget)
pub fn fnm_binary_candidate_dirs() -> Vec<PathBuf> {
    let mut dirs = brew_candidate_dirs();
    if let Some(home) = home_dir() {
        dirs.push(home.join(".local").join("share").join("fnm"));
        dirs.push(home.join(".fnm"));
        #[cfg(target_os = "macos")]
        dirs.push(home.join("Library").join("Application Support").join("fnm"));
    }
    #[cfg(target_os = "windows")]
    dirs.push(winget_links_dir());
    dirs
}

/// fnm 数据目录(已安装 Node 版本所在;与二进制目录不同)
pub fn fnm_data_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = home_dir() {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
            dirs.push(PathBuf::from(xdg).join("fnm"));
        }
        #[cfg(target_os = "macos")]
        dirs.push(home.join("Library").join("Application Support").join("fnm"));
        dirs.push(home.join(".local").join("share").join("fnm"));
        dirs.push(home.join(".fnm"));
    }
    #[cfg(target_os = "windows")]
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(PathBuf::from(local).join("fnm"));
    }
    dirs
}

/// 在指定 fnm 数据目录中定位默认版本的 npm(aliases/default/bin/npm)
pub fn fnm_default_npm_in(data_dir: &Path) -> Option<PathBuf> {
    for exe in exe_variants("npm") {
        let candidate = data_dir
            .join("aliases")
            .join("default")
            .join("bin")
            .join(exe);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// 扫描候选数据目录,定位 fnm 默认版本的 npm
pub fn fnm_default_npm() -> Option<PathBuf> {
    fnm_data_dirs()
        .iter()
        .find_map(|dir| fnm_default_npm_in(dir))
}

/// ~/.cargo/bin(Rust 工具链安装位置)
pub fn cargo_bin_dir() -> Option<PathBuf> {
    home_dir().map(|h| h.join(".cargo").join("bin"))
}

/// 读取 macOS 应用的 CFBundleShortVersionString(/Applications/{app}.app)
#[cfg(target_os = "macos")]
pub fn macos_app_version(app_name: &str) -> Option<String> {
    let plist = Path::new("/Applications")
        .join(format!("{}.app", app_name))
        .join("Contents")
        .join("Info.plist");
    plist_version(&plist)
}

/// 非 macOS 平台无 App 可读,恒为 None
#[cfg(not(target_os = "macos"))]
pub fn macos_app_version(_app_name: &str) -> Option<String> {
    None
}

/// 从 Info.plist 解析 CFBundleShortVersionString(经 plutil 转 XML 后取值)
#[cfg(target_os = "macos")]
pub fn plist_version(plist: &Path) -> Option<String> {
    // 应用未安装时快速返回,避免 plutil 对缺失文件报错
    if !plist.is_file() {
        return None;
    }
    let path = plist.to_string_lossy().to_string();
    let xml = duct::cmd("plutil", ["-convert", "xml1", "-o", "-", path.as_str()])
        .stderr_to_stdout()
        .read()
        .ok()?;
    let re = regex::Regex::new(r"<key>CFBundleShortVersionString</key>\s*<string>([^<]+)</string>")
        .ok()?;
    re.captures(&xml)?.get(1).map(|m| m.as_str().to_string())
}

/// 判断文件内容是否包含指定片段(文件不存在返回 false)
pub fn file_contains(path: &Path, needle: &str) -> bool {
    std::fs::read_to_string(path)
        .map(|content| content.contains(needle))
        .unwrap_or(false)
}

/// 当前用户 shell 配置文件路径(macOS: ~/.zshrc 或 ~/.bashrc;Windows: PowerShell profile)
pub fn shell_rc_path() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let home = home_dir()?;
        let shell = std::env::var("SHELL").unwrap_or_default();
        if shell.contains("bash") {
            Some(home.join(".bashrc"))
        } else {
            Some(home.join(".zshrc"))
        }
    }
    #[cfg(target_os = "windows")]
    {
        dirs::document_dir().map(|d| {
            d.join("PowerShell")
                .join("Microsoft.PowerShell_profile.ps1")
        })
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_executable(path: &Path) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }

    #[test]
    fn resolve_bin_finds_in_extra_dir() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("scxvoid_test_bin");
        std::fs::write(&path, "#!/bin/sh\n").unwrap();
        make_executable(&path);
        let found = resolve_bin("scxvoid_test_bin", &[dir.path().to_path_buf()]);
        assert_eq!(found, Some(path));
    }

    #[test]
    fn resolve_bin_missing_returns_none() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            resolve_bin("scxvoid_no_such_bin_xyz", &[dir.path().to_path_buf()]),
            None
        );
    }

    #[cfg(unix)]
    #[test]
    fn run_capture_bare_name_resolves_via_path() {
        // 回归:duct 对 &Path 不做 PATH 查找,裸命令名必须转 String 走
        // PATH(否则 fnm/brew 等全部误报未安装)
        assert_eq!(run_capture("sh", &["-c", "echo ok"]).as_deref(), Some("ok"));
    }

    #[cfg(unix)]
    #[test]
    fn run_capture_path_accepts_absolute_path() {
        let sh = resolve_bin("sh", &[]).expect("sh 应在 PATH 上");
        assert_eq!(
            run_capture_path(&sh, &["-c", "echo ok"]).as_deref(),
            Some("ok")
        );
    }

    #[cfg(unix)]
    #[test]
    fn run_capture_empty_output_returns_none() {
        assert_eq!(run_capture("sh", &["-c", "true"]), None);
        assert_eq!(run_capture("sh", &["-c", ":"]), None);
    }

    #[test]
    fn file_contains_checks_content() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.conf");
        std::fs::write(&path, "index-url = https://example.com\n").unwrap();
        assert!(file_contains(&path, "index-url"));
        assert!(!file_contains(&path, "nope"));
        assert!(!file_contains(&dir.path().join("missing.conf"), "x"));
    }

    #[test]
    fn fnm_default_npm_found_in_data_dir() {
        let dir = tempfile::tempdir().unwrap();
        let npm = dir
            .path()
            .join("aliases")
            .join("default")
            .join("bin")
            .join("npm");
        std::fs::create_dir_all(npm.parent().unwrap()).unwrap();
        std::fs::write(&npm, "#!/bin/sh\n").unwrap();
        assert_eq!(fnm_default_npm_in(dir.path()), Some(npm));
    }

    #[test]
    fn fnm_default_npm_missing_returns_none() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(fnm_default_npm_in(dir.path()), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn plist_version_parses_short_version() {
        let dir = tempfile::tempdir().unwrap();
        let plist = dir.path().join("Info.plist");
        std::fs::write(
            &plist,
            "<?xml version=\"1.0\"?>\n<plist version=\"1.0\">\n<dict>\n<key>CFBundleShortVersionString</key>\n<string>4.2.1</string>\n</dict>\n</plist>\n",
        )
        .unwrap();
        assert_eq!(plist_version(&plist).as_deref(), Some("4.2.1"));
    }
}
