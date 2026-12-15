use std::time::{Duration, Instant};

use tokio_util::sync::CancellationToken;

use crate::errors::ScxVoidError;
use crate::services::bench::config::BenchConfig;
use crate::services::bench::ollama::{GenerateOptions, GenerateRequest, OllamaClient};
use crate::services::bench::questions::{judge, BenchQuestion, JudgeResult};

/// 单题执行结果
#[derive(Debug, Clone)]
pub struct QuestionOutcome {
    /// 题目
    pub question: BenchQuestion,
    /// 模型回答（完整文本）
    pub response: String,
    /// 判分结果
    pub result: JudgeResult,
    /// 耗时（秒）
    pub elapsed_secs: f64,
    /// 生成速度（tokens/s）
    pub tokens_per_second: Option<f64>,
    /// 输入 token 数
    pub prompt_tokens: Option<u64>,
    /// 输出 token 数
    pub completion_tokens: Option<u64>,
}

/// 单个模型的测试结果
#[derive(Debug, Clone)]
pub struct ModelResult {
    /// 模型名称
    pub model: String,
    /// 各题结果
    pub outcomes: Vec<QuestionOutcome>,
    /// 是否被中断（Ctrl+C）
    pub interrupted: bool,
}

impl ModelResult {
    /// 总分（正确题数）
    pub fn score(&self) -> usize {
        self.outcomes
            .iter()
            .filter(|o| o.result == JudgeResult::Pass)
            .count()
    }

    /// 总题数
    pub fn total(&self) -> usize {
        self.outcomes.len()
    }

    /// 平均延迟（秒）
    pub fn avg_latency(&self) -> Option<f64> {
        if self.outcomes.is_empty() {
            return None;
        }
        let sum: f64 = self.outcomes.iter().map(|o| o.elapsed_secs).sum();
        Some(sum / self.outcomes.len() as f64)
    }

    /// 平均生成速度（tokens/s）
    pub fn avg_tps(&self) -> Option<f64> {
        let tps: Vec<f64> = self
            .outcomes
            .iter()
            .filter_map(|o| o.tokens_per_second)
            .collect();
        if tps.is_empty() {
            return None;
        }
        Some(tps.iter().sum::<f64>() / tps.len() as f64)
    }

    /// 分类得分：返回 (分类, 正确数, 总数)
    pub fn category_scores(&self) -> Vec<(String, usize, usize)> {
        let mut map: Vec<(String, usize, usize)> = Vec::new();
        for o in &self.outcomes {
            let key = o.question.category.clone();
            if let Some(entry) = map.iter_mut().find(|(c, _, _)| *c == key) {
                entry.2 += 1;
                if o.result == JudgeResult::Pass {
                    entry.1 += 1;
                }
            } else {
                map.push((key, if o.result == JudgeResult::Pass { 1 } else { 0 }, 1));
            }
        }
        map
    }
}

/// 执行基准测试：串行对每个模型跑全部题目。
///
/// 取消通过 `cancel` 协作完成（原为内部监听 Ctrl+C，改由调用方注入，
/// 便于 CLI 与 TUI 各自决定取消来源）；取消时保留已完成题目。
pub async fn run_bench<F>(
    config: &BenchConfig,
    client: &OllamaClient,
    models: &[String],
    questions: &[BenchQuestion],
    num_predict: Option<i32>,
    cancel: &CancellationToken,
    mut on_progress: F,
) -> Result<Vec<ModelResult>, ScxVoidError>
where
    F: FnMut(QuestionProgress),
{
    let timeout = Duration::from_secs(config.timeout_secs);
    let mut results = Vec::new();

    for model in models {
        let mut outcomes = Vec::new();
        let mut interrupted = false;

        for (idx, q) in questions.iter().enumerate() {
            on_progress(QuestionProgress::Started {
                model: model.clone(),
                index: idx,
                total: questions.len(),
                question: q.clone(),
            });

            let started = Instant::now();
            let request = GenerateRequest {
                model: model.clone(),
                prompt: q.prompt.clone(),
                stream: true,
                options: Some(GenerateOptions {
                    num_predict,
                    temperature: Some(0.0), // 确定性输出，保证判分稳定
                }),
            };

            // 流式片段转发给进度回调（问答模式忽略，TUI 用于实时预览）
            let mut forward_chunk = |chunk: &str| {
                on_progress(QuestionProgress::Chunk {
                    model: model.clone(),
                    text: chunk.to_string(),
                });
            };

            let result = tokio::select! {
                // 协作取消：中止当前题目，保留已完成的题目
                _ = cancel.cancelled() => {
                    interrupted = true;
                    Err(ScxVoidError::NetworkError("用户中止".to_string()))
                }
                r = client.generate_stream(&request, timeout, &mut forward_chunk) => r,
            };

            let elapsed = started.elapsed().as_secs_f64();

            match result {
                Ok(resp) => {
                    let result = judge(q, &resp.response);
                    let tokens_per_second = resp.tokens_per_second();
                    outcomes.push(QuestionOutcome {
                        question: q.clone(),
                        response: resp.response.clone(),
                        result: result.clone(),
                        elapsed_secs: elapsed,
                        tokens_per_second,
                        prompt_tokens: resp.prompt_eval_count,
                        completion_tokens: resp.eval_count,
                    });
                    on_progress(QuestionProgress::Finished {
                        model: model.clone(),
                        index: idx,
                        total: questions.len(),
                        question: q.clone(),
                        response: resp.response,
                        result,
                        elapsed_secs: elapsed,
                        tokens_per_second,
                    });
                }
                Err(e) => {
                    // 超时/网络错误：记为失败，继续下一题
                    let result = JudgeResult::Unknown(e.to_string());
                    outcomes.push(QuestionOutcome {
                        question: q.clone(),
                        response: String::new(),
                        result: result.clone(),
                        elapsed_secs: elapsed,
                        tokens_per_second: None,
                        prompt_tokens: None,
                        completion_tokens: None,
                    });
                    on_progress(QuestionProgress::Failed {
                        model: model.clone(),
                        index: idx,
                        total: questions.len(),
                        question: q.clone(),
                        reason: e.to_string(),
                        elapsed_secs: elapsed,
                    });

                    if interrupted {
                        break;
                    }
                    // 非中止类错误继续跑下一题
                }
            }

            if interrupted {
                break;
            }
        }

        results.push(ModelResult {
            model: model.clone(),
            outcomes,
            interrupted,
        });

        if interrupted {
            break;
        }
    }

    Ok(results)
}

/// 进度回调事件
#[derive(Debug)]
pub enum QuestionProgress {
    /// 开始一题
    Started {
        model: String,
        index: usize,
        total: usize,
        question: BenchQuestion,
    },
    /// 流式输出片段（每收到一块回调一次；供 TUI 实时展示回答预览）
    Chunk { model: String, text: String },
    /// 完成一题
    Finished {
        model: String,
        index: usize,
        total: usize,
        question: BenchQuestion,
        response: String,
        result: JudgeResult,
        elapsed_secs: f64,
        tokens_per_second: Option<f64>,
    },
    /// 一题失败（超时/错误/取消）
    Failed {
        model: String,
        index: usize,
        total: usize,
        question: BenchQuestion,
        reason: String,
        elapsed_secs: f64,
    },
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::bench::config::BenchConfig;
    use crate::services::bench::ollama::{GenerateOptions, GenerateRequest, OllamaClient};
    use crate::services::bench::questions::builtin_questions;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::thread;

    /// 启动简易 mock Ollama 服务器，返回监听地址
    fn spawn_mock_ollama() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("绑定失败");
        let addr = listener.local_addr().expect("获取地址失败");

        thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.expect("接受连接失败");
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();

                if req.contains("/api/tags") {
                    let body = r#"{"models":[{"name":"mock-model","size":123,"details":{"family":"test","parameter_size":"1B"}}]}"#;
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    stream.write_all(resp.as_bytes()).ok();
                } else if req.contains("/api/generate") {
                    let chunks = [
                        r#"{"response":"答案是 ","done":false}"#,
                        r#"{"response":"42","done":false}"#,
                        r#"{"response":"","done":true,"total_duration":1000000000,"eval_count":10,"eval_duration":500000000,"prompt_eval_count":5}"#,
                    ];
                    let mut body = String::new();
                    for c in chunks {
                        body.push_str(c);
                        body.push('\n');
                    }
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nContent-Length: {}\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    stream.write_all(resp.as_bytes()).ok();
                    let _ = stream.read(&mut buf);
                } else {
                    let resp = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n";
                    stream.write_all(resp.as_bytes()).ok();
                }
                stream.flush().ok();
            }
        });

        format!("http://{}", addr)
    }

    #[tokio::test]
    async fn mock_tags_and_list_models() {
        let host = spawn_mock_ollama();
        let client = OllamaClient::new(&host);

        client.ping().await.expect("ping 失败");
        let models = client.list_models().await.expect("列模型失败");
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].name, "mock-model");
    }

    #[tokio::test]
    async fn mock_generate_stream_accumulates() {
        let host = spawn_mock_ollama();
        let client = OllamaClient::new(&host);

        let request = GenerateRequest {
            model: "mock-model".to_string(),
            prompt: "1+1=?".to_string(),
            stream: true,
            options: Some(GenerateOptions {
                num_predict: Some(10),
                temperature: Some(0.0),
            }),
        };

        let mut received = String::new();
        let resp = client
            .generate_stream(&request, Duration::from_secs(5), |chunk| {
                received.push_str(chunk);
            })
            .await
            .expect("生成失败");

        assert_eq!(received, "答案是 42");
        assert_eq!(resp.response, "答案是 42");
        assert_eq!(resp.tokens_per_second(), Some(20.0));
        assert_eq!(resp.prompt_eval_count, Some(5));
        assert_eq!(resp.eval_count, Some(10));
    }

    #[tokio::test]
    async fn run_bench_end_to_end_with_mock() {
        let host = spawn_mock_ollama();
        let client = OllamaClient::new(&host);

        let cfg = BenchConfig {
            host: host.clone(),
            timeout_secs: 5,
            default_categories: vec!["math".to_string()],
            questions: vec![],
        };

        let questions: Vec<_> = builtin_questions()
            .into_iter()
            .filter(|q| q.category == "math")
            .collect();

        let mut progress_count = 0usize;
        let results = run_bench(
            &cfg,
            &client,
            &["mock-model".to_string()],
            &questions,
            Some(10),
            &CancellationToken::new(),
            |progress| {
                if let QuestionProgress::Started { .. } = progress {
                    progress_count += 1;
                }
            },
        )
        .await
        .expect("执行失败");

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].model, "mock-model");
        assert_eq!(results[0].total(), questions.len());
        assert_eq!(progress_count, questions.len());
        assert!(results[0].avg_latency().is_some());
    }

    /// 取消后应保留已完成题目：第 1 题正常完成，第 2 题记为“用户中止”
    #[tokio::test]
    async fn cancel_preserves_completed_outcomes() {
        let host = spawn_mock_ollama();
        let client = OllamaClient::new(&host);

        let cfg = BenchConfig {
            host: host.clone(),
            timeout_secs: 5,
            default_categories: vec!["math".to_string()],
            questions: vec![],
        };

        let questions: Vec<_> = builtin_questions()
            .into_iter()
            .filter(|q| q.category == "math")
            .collect();
        assert!(questions.len() >= 2, "math 分类至少需要 2 题");

        let cancel = CancellationToken::new();
        let trigger = cancel.clone();
        let mut started_count = 0usize;
        let results = run_bench(
            &cfg,
            &client,
            &["mock-model".to_string()],
            &questions,
            Some(10),
            &cancel,
            move |progress| {
                if let QuestionProgress::Started { .. } = progress {
                    started_count += 1;
                    if started_count == 2 {
                        trigger.cancel(); // 第二题开始时取消
                    }
                }
            },
        )
        .await
        .expect("执行失败");

        assert!(results[0].interrupted);
        assert_eq!(results[0].outcomes.len(), 2);
        assert!(!matches!(
            &results[0].outcomes[0].result,
            JudgeResult::Unknown(r) if r.contains("用户中止")
        ));
        assert!(matches!(
            &results[0].outcomes[1].result,
            JudgeResult::Unknown(r) if r.contains("用户中止")
        ));
    }
}

#[cfg(test)]
mod real_ollama_tests {
    use super::*;
    use crate::services::bench::config::BenchConfig;
    use crate::services::bench::questions::builtin_questions;

    /// 真实 Ollama 联调：验证单模型单题完整链路
    /// 需要本地 Ollama 服务，手动运行: cargo test --bin scx-void real_ollama -- --ignored
    #[tokio::test]
    #[ignore]
    async fn real_ollama_single_question() {
        let cfg = BenchConfig::default();
        let client = OllamaClient::new(&cfg.host);
        client.ping().await.expect("Ollama 未运行");

        let models = client.list_models().await.expect("列模型失败");
        if models.is_empty() {
            println!("本地无模型，跳过");
            return;
        }

        let questions: Vec<_> = builtin_questions()
            .into_iter()
            .filter(|q| q.name == "GSM8K-01")
            .collect();

        let results = run_bench(
            &cfg,
            &client,
            &[models[0].name.clone()],
            &questions,
            Some(32),
            &CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("执行失败");

        assert_eq!(results[0].total(), 1);
        println!(
            "模型 {} 回答: {:?}",
            models[0].name, results[0].outcomes[0].response
        );
        println!(
            "判分: {:?}, 耗时: {:.1}s",
            results[0].outcomes[0].result, results[0].outcomes[0].elapsed_secs
        );
    }
}
