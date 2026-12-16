use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

pub struct JdkInstaller;

impl Installer for JdkInstaller {
    fn id(&self) -> &'static str {
        "jdk"
    }

    fn name(&self) -> &str {
        "JDK (Eclipse Temurin)"
    }

    fn group(&self) -> Group {
        Group::Java
    }

    fn recommended(&self) -> bool {
        true
    }

    fn steps(&self) -> InstallSteps {
        InstallSteps {
            // cask temurin 跟随最新 GA;winget 为带版本 ID,新 GA 发布后需手动跟进
            macos: InstallStep::Brew {
                cask: true,
                name: "temurin",
            },
            windows: InstallStep::Winget("EclipseAdoptium.Temurin.27.JDK"),
        }
    }

    fn is_installed(&self) -> Option<String> {
        detect::run_capture("java", &["-version"]).and_then(parse_java_version)
    }
}

/// 从 `java -version` 输出解析版本(取首行引号内的内容)
fn parse_java_version(output: String) -> Option<String> {
    let line = output.lines().next()?;
    let start = line.find('"')? + 1;
    let rest = &line[start..];
    let end = rest.find('"')?;
    let version = &rest[..end];
    if version.is_empty() {
        None
    } else {
        Some(version.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quoted_version() {
        let out =
            "openjdk version \"27.0.1\" 2025-10-21\nOpenJDK Runtime Environment Temurin-27.0.1+12"
                .to_string();
        assert_eq!(parse_java_version(out).as_deref(), Some("27.0.1"));
    }

    #[test]
    fn parses_major_only_version() {
        assert_eq!(
            parse_java_version("openjdk version \"21\" 2023-09-19".to_string()).as_deref(),
            Some("21")
        );
    }

    #[test]
    fn returns_none_without_quotes() {
        assert_eq!(parse_java_version("command not found".to_string()), None);
    }
}
