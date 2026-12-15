use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::errors::ScxVoidError;

/// Ollama REST API 客户端（当前新版接口）
#[derive(Clone)]
pub struct OllamaClient {
    host: String,
    client: reqwest::Client,
}

/// GET /api/tags 返回的模型信息
#[derive(Debug, Clone, Deserialize)]
pub struct OllamaModel {
    /// 模型名称，如 qwen3:8b
    pub name: String,
    /// 模型参数量描述（可能为空）
    #[serde(default)]
    pub details: ModelDetails,
    /// 模型文件大小（字节）
    #[serde(default)]
    pub size: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[allow(dead_code)]
pub struct ModelDetails {
    #[serde(default)]
    pub family: Option<String>,
    #[serde(default)]
    pub parameter_size: Option<String>,
    #[serde(default)]
    pub quantization_level: Option<String>,
}

/// POST /api/generate 请求体
#[derive(Debug, Serialize)]
pub struct GenerateRequest {
    pub model: String,
    pub prompt: String,
    /// 是否流式返回
    pub stream: bool,
    /// 最大输出 token 数
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<GenerateOptions>,
}

#[derive(Debug, Serialize)]
pub struct GenerateOptions {
    /// 限制生成 token 数
    #[serde(skip_serializing_if = "Option::is_none")]
    pub num_predict: Option<i32>,
    /// 温度
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
}

/// 流式响应中每一行的结构（非流式时为完整结构）
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct GenerateResponse {
    /// 生成的文本片段
    #[serde(default)]
    pub response: String,
    /// 是否最后一块
    #[serde(default)]
    pub done: bool,
    /// 总耗时（纳秒）
    #[serde(default)]
    pub total_duration: Option<u64>,
    /// 生成 token 数
    #[serde(default)]
    pub eval_count: Option<u64>,
    /// 生成阶段耗时（纳秒）
    #[serde(default)]
    pub eval_duration: Option<u64>,
    /// 提示词 token 数
    #[serde(default)]
    pub prompt_eval_count: Option<u64>,
    /// 错误信息（API 错误时返回）
    #[serde(default)]
    pub error: Option<String>,
}

impl GenerateResponse {
    /// 生成速度（tokens/s），无数据时返回 None
    pub fn tokens_per_second(&self) -> Option<f64> {
        let tokens = self.eval_count? as f64;
        let duration_ns = self.eval_duration? as f64;
        if duration_ns <= 0.0 {
            return None;
        }
        Some(tokens / (duration_ns / 1e9))
    }

    /// 总耗时（秒），无数据时返回 None
    pub fn total_seconds(&self) -> Option<f64> {
        self.total_duration.map(|ns| ns as f64 / 1e9)
    }
}

impl OllamaClient {
    pub fn new(host: &str) -> Self {
        let client = reqwest::Client::new();
        Self {
            host: host.trim_end_matches('/').to_string(),
            client,
        }
    }

    /// 检查服务是否可用：GET /api/tags
    pub async fn ping(&self) -> Result<(), ScxVoidError> {
        let resp = self
            .client
            .get(format!("{}/api/tags", self.host))
            .send()
            .await
            .map_err(|e| {
                ScxVoidError::NetworkError(format!("无法连接 Ollama ({})：{}", self.host, e))
            })?;

        if !resp.status().is_success() {
            return Err(ScxVoidError::NetworkError(format!(
                "Ollama 返回错误状态: HTTP {}",
                resp.status()
            )));
        }
        Ok(())
    }

    /// 列出本地模型：GET /api/tags
    pub async fn list_models(&self) -> Result<Vec<OllamaModel>, ScxVoidError> {
        let resp = self
            .client
            .get(format!("{}/api/tags", self.host))
            .send()
            .await?;

        let body: TagsResponse = resp.json().await?;
        Ok(body.models)
    }

    /// 流式生成：POST /api/generate
    ///
    /// 逐行解析响应 JSON，累积完整回答；每收到一块返回一次进度。
    /// 单题超时由调用方通过 reqwest 超时控制。
    pub async fn generate_stream<F>(
        &self,
        request: &GenerateRequest,
        timeout: Duration,
        mut on_chunk: F,
    ) -> Result<GenerateResponse, ScxVoidError>
    where
        F: FnMut(&str),
    {
        let client = reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .map_err(|e| ScxVoidError::NetworkError(format!("创建 HTTP 客户端失败: {}", e)))?;

        let resp = client
            .post(format!("{}/api/generate", self.host))
            .json(request)
            .send()
            .await
            .map_err(|e| ScxVoidError::NetworkError(format!("请求 Ollama 失败: {}", e)))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(ScxVoidError::NetworkError(format!(
                "Ollama 返回错误: HTTP {} - {}",
                status, text
            )));
        }

        // 流式响应：每行一个 JSON 对象
        let mut stream = resp.bytes_stream();
        use futures_util::StreamExt;

        let mut full_text = String::new();
        let mut last: Option<GenerateResponse> = None;

        while let Some(chunk) = stream.next().await {
            let chunk =
                chunk.map_err(|e| ScxVoidError::NetworkError(format!("读取响应失败: {}", e)))?;
            let text = String::from_utf8_lossy(&chunk);

            for line in text.lines() {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                let parsed: GenerateResponse = serde_json::from_str(line).map_err(|e| {
                    ScxVoidError::NetworkError(format!("解析响应失败: {} (line: {})", e, line))
                })?;

                if let Some(err) = parsed.error.clone() {
                    return Err(ScxVoidError::NetworkError(format!("Ollama 错误: {}", err)));
                }

                if !parsed.response.is_empty() {
                    full_text.push_str(&parsed.response);
                    on_chunk(&parsed.response);
                }
                last = Some(parsed);
            }
        }

        let result =
            last.ok_or_else(|| ScxVoidError::NetworkError("未收到任何响应".to_string()))?;
        // 返回完整累积文本（response 字段已覆盖单块），其余统计字段来自最后一块
        let mut final_resp = result;
        final_resp.response = full_text;
        Ok(final_resp)
    }
}

#[derive(Debug, Deserialize)]
struct TagsResponse {
    models: Vec<OllamaModel>,
}
