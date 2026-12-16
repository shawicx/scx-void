use clap::{Parser, Subcommand};

mod cli;
mod errors;
mod platform;
mod services;
mod tui;
mod utils;

#[derive(Parser)]
#[command(name = "scx-void")]
#[command(version = env!("CARGO_PKG_VERSION"))]
#[command(about = "用于项目管理和系统操作的多功能命令行工具", long_about = None)]
struct Cli {
    /// 禁用 TUI 界面（支持的命令回退为问答模式）
    #[arg(long, global = true)]
    no_tui: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// 项目相关命令
    Project {
        #[command(subcommand)]
        command: cli::ProjectCommands,
    },
    /// 系统相关命令
    System {
        #[command(subcommand)]
        command: cli::SystemCommands,
    },
    /// 开发环境安装命令
    Setup {
        #[command(subcommand)]
        command: cli::SetupCommands,
    },
    /// 文件格式转换
    Convert {
        /// 输入文件路径。未提供时交互式提示输入
        file: Option<String>,

        /// 目标格式（如 png）。未提供时交互式选择
        #[arg(short, long)]
        format: Option<String>,

        /// 输出文件路径。未提供则同目录同名换后缀
        #[arg(short, long)]
        output: Option<String>,

        /// 允许覆盖已存在的输出文件
        #[arg(long)]
        overwrite: bool,
    },
    /// 图片压缩为 WebP
    Compress {
        /// 输入文件路径。未提供时交互式提示输入
        file: Option<String>,

        /// 压缩质量 1-100。未提供时交互式选择预设
        #[arg(short, long)]
        quality: Option<u8>,

        /// 输出文件路径。未提供则同目录同名换 .webp
        #[arg(short, long)]
        output: Option<String>,

        /// 允许覆盖已存在的输出文件
        #[arg(long)]
        overwrite: bool,
    },
    /// 版本发布：多项目仓库自动识别子项目（Node CLI / Tauri / Android / Swift），更新版本、打 tag、推送（Node 可选 npm 发布）
    Release {
        #[command(flatten)]
        args: cli::ReleaseArgs,
    },
    /// 生成/更新 CHANGELOG：按版本 tag 切割提交记录，新版本在前
    Changelog {
        #[command(subcommand)]
        command: cli::ChangelogSubCommands,
    },
    /// Ollama 本地模型基准测试（交互式：选模型、选题库、出报告）
    Bench {
        /// 查看/初始化全局配置文件
        #[arg(long = "config")]
        config: bool,
    },
    #[cfg(feature = "audio")]
    /// 音频转录相关命令
    Audio {
        #[command(subcommand)]
        command: cli::AudioSubCommands,
    },
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    if cli.no_tui {
        tui::set_disabled(true);
    }

    match cli.command {
        Commands::Project { command } => {
            cli::ProjectCommands::run(command).await;
        }
        Commands::System { command } => {
            if let Err(e) = cli::SystemCommands::run(command).await {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        }
        Commands::Setup { command } => {
            if let Err(e) = cli::SetupCommands::run(command).await {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        }
        Commands::Convert {
            file,
            format,
            output,
            overwrite,
        } => {
            if let Err(e) = cli::run_convert(file, format, output, overwrite).await {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        }
        Commands::Compress {
            file,
            quality,
            output,
            overwrite,
        } => {
            if let Err(e) = cli::run_compress(file, quality, output, overwrite).await {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        }
        Commands::Release { args } => {
            if let Err(e) = cli::run_release(args).await {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        }
        Commands::Changelog { command } => {
            if let Err(e) = cli::run_changelog(command).await {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        }
        Commands::Bench { config } => {
            let cmd = if config {
                cli::BenchCommand::Config
            } else {
                cli::BenchCommand::Run
            };
            if let Err(e) = cli::run_bench_command(cmd).await {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        }
        #[cfg(feature = "audio")]
        Commands::Audio { command } => {
            let audio_command = cli::AudioCommands { command };
            if let Err(e) = audio_command.run().await {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        }
    }
}
