use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use crate::services::bench::questions::{BenchQuestion, MatchMode, QuestionSource};

/// 全局配置文件路径：~/.scx-void/config.toml
pub fn config_path() -> PathBuf {
    dirs::home_dir()
        .expect("无法获取用户主目录")
        .join(".scx-void")
        .join("config.toml")
}

/// bench 相关的配置节
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BenchConfig {
    /// Ollama 服务地址
    pub host: String,
    /// 单题超时（秒）
    pub timeout_secs: u64,
    /// 交互时默认勾选的题库类别
    pub default_categories: Vec<String>,
    /// 自定义题目（与内置题库合并）
    pub questions: Vec<CustomQuestion>,
}

impl Default for BenchConfig {
    fn default() -> Self {
        Self {
            host: "http://localhost:11434".to_string(),
            timeout_secs: 120,
            default_categories: vec![
                "math".to_string(),
                "logic".to_string(),
                "code".to_string(),
            ],
            questions: Vec::new(),
        }
    }
}

/// 配置文件中的自定义题目
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomQuestion {
    /// 题目分类（默认 custom）
    #[serde(default = "default_category")]
    pub category: String,
    /// 题目名称
    pub name: String,
    /// 提示词
    pub prompt: String,
    /// 期望答案
    pub answer: String,
    /// 判分模式
    #[serde(default)]
    pub match_mode: MatchMode,
}

fn default_category() -> String {
    "custom".to_string()
}

/// 配置错误
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("无法读取配置文件 {path}: {reason}")]
    Read { path: String, reason: String },
    #[error("配置文件格式错误 {path}: {reason}")]
    Parse { path: String, reason: String },
    #[error("无法写入配置文件 {path}: {reason}")]
    #[allow(dead_code)]
    Write { path: String, reason: String },
}

/// 加载全局配置；文件不存在时返回默认配置
pub fn load_config() -> Result<BenchConfig, ConfigError> {
    let path = config_path();
    if !path.exists() {
        return Ok(BenchConfig::default());
    }
    let text = fs::read_to_string(&path).map_err(|e| ConfigError::Read {
        path: path.display().to_string(),
        reason: e.to_string(),
    })?;
    toml::from_str(&text).map_err(|e| ConfigError::Parse {
        path: path.display().to_string(),
        reason: e.to_string(),
    })
}

/// 内置题库的默认配置文件模板
pub fn default_config_toml() -> String {
    let cfg = BenchConfig::default();
    toml::to_string_pretty(&cfg).expect("序列化默认配置失败")
}

/// 将自定义题目转换为内置题目类型
pub fn custom_to_question(c: &CustomQuestion) -> BenchQuestion {
    BenchQuestion {
        category: c.category.clone(),
        name: c.name.clone(),
        prompt: c.prompt.clone(),
        answer: c.answer.clone(),
        match_mode: c.match_mode.clone(),
        source: QuestionSource::Custom,
    }
}