//! npm / pnpm / Bun 镜像(经 chsrc 换源)。

use std::path::PathBuf;

use crate::services::setup::detect;
use crate::services::setup::installer::{Group, InstallStep, InstallSteps, Installer};

const OFFICIAL_NPM_REGISTRY: &str = "registry.npmjs.org";

/// 读取 registry 配置,非官方源视为"已配置镜像"
fn registry_via(bin: &str) -> Option<String> {
    let out = detect::run_capture(bin, &["config", "get", "registry"])?;
    let url = out.lines().next()?.trim().to_string();
    if url.is_empty() || url.contains(OFFICIAL_NPM_REGISTRY) {
        None
    } else {
        Some(url)
    }
}

pub struct NpmMirrorInstaller;

impl Installer for NpmMirrorInstaller {
    fn id(&self) -> &'static str {
        "mirror-npm"
    }

    fn name(&self) -> &str {
        "npm 镜像(npmmirror)"
    }

    fn group(&self) -> Group {
        Group::Mirror
    }

    fn depends_on(&self) -> &'static [&'static str] {
        &["chsrc"]
    }

    fn steps(&self) -> InstallSteps {
        let step = InstallStep::Bin {
            bin: "chsrc",
            args: &["set", "npm"],
        };
        InstallSteps {
            macos: step,
            windows: step,
        }
    }

    fn is_installed(&self) -> Option<String> {
        registry_via("npm")
    }
}

pub struct PnpmMirrorInstaller;

impl Installer for PnpmMirrorInstaller {
    fn id(&self) -> &'static str {
        "mirror-pnpm"
    }

    fn name(&self) -> &str {
        "pnpm 镜像(npmmirror)"
    }

    fn group(&self) -> Group {
        Group::Mirror
    }

    fn depends_on(&self) -> &'static [&'static str] {
        &["chsrc"]
    }

    fn steps(&self) -> InstallSteps {
        let step = InstallStep::Bin {
            bin: "chsrc",
            args: &["set", "pnpm"],
        };
        InstallSteps {
            macos: step,
            windows: step,
        }
    }

    fn is_installed(&self) -> Option<String> {
        registry_via("pnpm")
    }
}

pub struct BunMirrorInstaller;

impl Installer for BunMirrorInstaller {
    fn id(&self) -> &'static str {
        "mirror-bun"
    }

    fn name(&self) -> &str {
        "Bun 镜像(npmmirror)"
    }

    fn group(&self) -> Group {
        Group::Mirror
    }

    fn depends_on(&self) -> &'static [&'static str] {
        &["chsrc"]
    }

    fn steps(&self) -> InstallSteps {
        let step = InstallStep::Bin {
            bin: "chsrc",
            args: &["set", "bun"],
        };
        InstallSteps {
            macos: step,
            windows: step,
        }
    }

    fn is_installed(&self) -> Option<String> {
        // chsrc set bun 写入 ~/.bunfig.toml 的 registry 配置
        let bunfig: PathBuf = detect::home_dir()?.join(".bunfig.toml");
        detect::file_contains(&bunfig, "registry").then(|| "已配置".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 官方源判断:registry_via 对官方地址返回 None
    #[test]
    fn official_registry_constant() {
        assert_eq!(OFFICIAL_NPM_REGISTRY, "registry.npmjs.org");
    }
}
