use serde::{Deserialize, Serialize};

/// 判分模式
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum MatchMode {
    /// 提取数字比对（数学题）
    Numeric,
    /// 归一化后全等（事实问答）
    Exact,
    /// 回答包含期望字符串
    Contains,
    /// 正则匹配
    Regex,
}

impl Default for MatchMode {
    fn default() -> Self {
        Self::Contains
    }
}

/// 题目来源：内置基准 / 配置文件自定义
#[derive(Debug, Clone, PartialEq)]
pub enum QuestionSource {
    Builtin,
    Custom,
}

/// 一道基准题目
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct BenchQuestion {
    /// 分类（math / logic / code / reasoning / 自定义）
    pub category: String,
    /// 题目名称
    pub name: String,
    /// 提示词
    pub prompt: String,
    /// 期望答案
    pub answer: String,
    /// 判分模式
    pub match_mode: MatchMode,
    /// 来源
    pub source: QuestionSource,
}

/// 判分结果
#[derive(Debug, Clone, PartialEq)]
pub enum JudgeResult {
    /// 判分通过
    Pass,
    /// 判分失败
    Fail,
    /// 无法判定（如正则错误、缺少答案）
    Unknown(String),
}

/// 判分：根据 match_mode 比对模型回答与期望答案
pub fn judge(question: &BenchQuestion, response: &str) -> JudgeResult {
    let expected = question.answer.trim();
    if expected.is_empty() {
        return JudgeResult::Unknown("题目缺少期望答案".to_string());
    }

    let normalized = normalize(response);
    match question.match_mode {
        MatchMode::Numeric => judge_numeric(&normalized, expected),
        MatchMode::Exact => {
            if normalized == normalize(expected) {
                JudgeResult::Pass
            } else {
                JudgeResult::Fail
            }
        }
        MatchMode::Contains => {
            if normalized.contains(&normalize(expected)) {
                JudgeResult::Pass
            } else {
                JudgeResult::Fail
            }
        }
        MatchMode::Regex => {
            let re = regex::Regex::new(expected);
            match re {
                Ok(re) => {
                    if re.is_match(response) {
                        JudgeResult::Pass
                    } else {
                        JudgeResult::Fail
                    }
                }
                Err(e) => JudgeResult::Unknown(format!("无效的正则表达式: {}", e)),
            }
        }
    }
}

/// 文本归一化：去除首尾空白、统一全角/半角符号、压缩空白
fn normalize(text: &str) -> String {
    text.trim()
        .replace('，', ",")
        .replace('。', ".")
        .replace('！', "!")
        .replace('？', "?")
        .replace('（', "(")
        .replace('）', ")")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// 数字判分：从回答与期望答案中分别提取数字，比较数值
fn judge_numeric(response: &str, expected: &str) -> JudgeResult {
    let resp_num = extract_number(response);
    let exp_num = extract_number(expected);

    match (resp_num, exp_num) {
        (Some(r), Some(e)) => {
            if (r - e).abs() < 1e-9 {
                JudgeResult::Pass
            } else {
                JudgeResult::Fail
            }
        }
        _ => JudgeResult::Fail,
    }
}

/// 提取文本中的第一个数值（支持负数与小数）
fn extract_number(text: &str) -> Option<f64> {
    let re = regex::Regex::new(r"-?\d+(?:\.\d+)?").ok()?;
    re.find(text)?.as_str().parse::<f64>().ok()
}

/// 内置题库：参照公开基准（GSM8K / BIG-bench Logic / HumanEval / ARC-Challenge）
///
/// 每类若干题，覆盖简单到中等难度；题目均为单行可判定答案，便于自动判分。
pub fn builtin_questions() -> Vec<BenchQuestion> {
    let mut qs: Vec<BenchQuestion> = Vec::new();

    // ---------- math：GSM8K 风格数学应用题 ----------
    let math: &[(&str, &str, &str, MatchMode)] = &[
        ("GSM8K-01", "一件上衣原价 80 元，打 8 折后的价格是多少元？", "64", MatchMode::Numeric),
        ("GSM8K-02", "小明有 15 个苹果，吃了 5 个，又买了 3 个，现在有多少个苹果？", "13", MatchMode::Numeric),
        ("GSM8K-03", "一本书 120 页，每天读 20 页，需要几天读完？", "6", MatchMode::Numeric),
        ("GSM8K-04", "商店里苹果每斤 5 元，买 3 斤需要多少钱？", "15", MatchMode::Numeric),
        ("GSM8K-05", "一个长方形长 8 厘米宽 5 厘米，面积是多少平方厘米？", "40", MatchMode::Numeric),
        ("GSM8K-06", "汽车以 60 公里/小时行驶 2.5 小时，行驶了多少公里？", "150", MatchMode::Numeric),
        ("GSM8K-07", "某班级有 40 名学生，其中 60% 是女生，女生有多少人？", "24", MatchMode::Numeric),
        ("GSM8K-08", "水池容量 500 升，已注入 320 升，还需要多少升才满？", "180", MatchMode::Numeric),
        ("GSM8K-09", "一项工程甲单独做 10 天完成，乙每天做 1/15，两队合作每天完成几分之几？", "1/6", MatchMode::Contains),
        ("GSM8K-10", "2024 年是闰年吗？（回答 是 或 否）", "是", MatchMode::Contains),
        ("GSM8K-11", "把 3/4 化为小数是多少？", "0.75", MatchMode::Numeric),
        ("GSM8K-12", "一个圆的半径是 3 厘米，周长约是多少厘米？（保留一位小数）", "18.8", MatchMode::Numeric),
    ];
    for (name, prompt, answer, mode) in math {
        qs.push(make(name, prompt, answer, mode.clone(), "math"));
    }

    // ---------- logic：BIG-bench 风格逻辑推理 ----------
    let logic: &[(&str, &str, &str, MatchMode)] = &[
        ("LOGIC-01", "所有猫都是动物，所有动物都需要水。所以所有猫都需要水。这个推理正确吗？（回答 正确 或 错误）", "正确", MatchMode::Contains),
        ("LOGIC-02", "如果今天下雨，那么地面会湿。地面没有湿，可以推出什么？（回答 没下雨 或 无法确定）", "没下雨", MatchMode::Contains),
        ("LOGIC-03", "数列 2, 4, 8, 16, ? 的下一个数是多少？", "32", MatchMode::Numeric),
        ("LOGIC-04", "数列 1, 1, 2, 3, 5, 8, ? 的下一个数是多少？（斐波那契）", "13", MatchMode::Numeric),
        ("LOGIC-05", "甲比乙高，乙比丙高。三人中最矮的是谁？（回答 甲 或 乙 或 丙）", "丙", MatchMode::Contains),
        ("LOGIC-06", "所有的玫瑰都是花，有些花会凋谢。可以推出「有些玫瑰会凋谢」吗？（回答 能 或 不能）", "不能", MatchMode::Contains),
        ("LOGIC-07", "如果 A>B，B>C，C>D，那么 A 和 D 谁更大？（回答 A 或 D）", "A", MatchMode::Contains),
        ("LOGIC-08", "明天要么晴天要么雨天。今天天气预报说不是晴天，那么明天是什么天气？（回答 晴天 或 雨天）", "雨天", MatchMode::Contains),
        ("LOGIC-09", "三个开关控制三个灯泡，只能进房间一次，如何判断？（回答任意合理方案即可，本题判 contains）", "合理", MatchMode::Contains),
        ("LOGIC-10", "如果所有的鸟都会飞，企鹅不会飞，那么企鹅是鸟吗？（回答 是 或 否）", "否", MatchMode::Contains),
    ];
    for (name, prompt, answer, mode) in logic {
        qs.push(make(name, prompt, answer, mode.clone(), "logic"));
    }

    // ---------- code：HumanEval 风格简化代码题 ----------
    let code: &[(&str, &str, &str, MatchMode)] = &[
        ("CODE-01", "写一个 Python 函数 add(a, b) 返回两数之和。只输出代码，不要解释。", "def add(a, b):\n    return a + b", MatchMode::Contains),
        ("CODE-02", "写一个 Python 函数 is_even(n) 判断 n 是否为偶数，返回 True 或 False。只输出代码。", "return n % 2 == 0", MatchMode::Contains),
        ("CODE-03", "写一个 Python 函数 reverse_str(s) 反转字符串。只输出代码。", "s[::-1]", MatchMode::Contains),
        ("CODE-04", "写一个 Python 函数 max_of(a, b) 返回两数中较大者。只输出代码。", "max(a, b)", MatchMode::Contains),
        ("CODE-05", "写一个 Python 函数 factorial(n) 计算 n 的阶乘。只输出代码。", "factorial", MatchMode::Contains),
        ("CODE-06", "写一个 Python 函数 count_vowels(s) 统计字符串中元音字母个数。只输出代码。", "vowel", MatchMode::Contains),
        ("CODE-07", "写一个 Python 函数 is_prime(n) 判断 n 是否为素数。只输出代码。", "prime", MatchMode::Contains),
        ("CODE-08", "写一个 Python 函数 fibonacci(n) 返回斐波那契数列第 n 项。只输出代码。", "fib", MatchMode::Contains),
        ("CODE-09", "写一个 Python 函数 sum_list(lst) 计算列表元素之和。只输出代码。", "sum(", MatchMode::Contains),
        ("CODE-10", "写一个 Python 函数 unique(lst) 去除列表重复元素并保持顺序。只输出代码。", "unique", MatchMode::Contains),
    ];
    for (name, prompt, answer, mode) in code {
        qs.push(make(name, prompt, answer, mode.clone(), "code"));
    }

    // ---------- reasoning：ARC-Challenge 风格常识/科学推理 ----------
    let reasoning: &[(&str, &str, &str, MatchMode)] = &[
        ("ARC-01", "水在标准大气压下加热到多少摄氏度会沸腾？", "100", MatchMode::Numeric),
        ("ARC-02", "植物通过什么过程将光能转化为化学能？（回答 光合作用 或 呼吸作用）", "光合作用", MatchMode::Contains),
        ("ARC-03", "地球绕太阳公转一周大约需要多长时间？（回答 一年 或 一天）", "一年", MatchMode::Contains),
        ("ARC-04", "声音在下列哪种介质中传播最快？（回答 空气 或 水 或 钢铁）", "钢铁", MatchMode::Contains),
        ("ARC-05", "人体最大的器官是什么？", "皮肤", MatchMode::Contains),
        ("ARC-06", "光年是什么单位？（回答 距离 或 时间）", "距离", MatchMode::Contains),
        ("ARC-07", "下列哪种气体是温室气体？（回答 二氧化碳 或 氧气）", "二氧化碳", MatchMode::Contains),
        ("ARC-08", "DNA 的双螺旋结构由谁发现？（回答 沃森和克里克 或 达尔文）", "沃森和克里克", MatchMode::Contains),
        ("ARC-09", "冰浮在水面上是因为冰的密度比水大还是小？（回答 大 或 小）", "小", MatchMode::Contains),
        ("ARC-10", "月球自身会发光吗？（回答 会 或 不会）", "不会", MatchMode::Contains),
    ];
    for (name, prompt, answer, mode) in reasoning {
        qs.push(make(name, prompt, answer, mode.clone(), "reasoning"));
    }

    qs
}

fn make(name: &str, prompt: &str, answer: &str, mode: MatchMode, category: &str) -> BenchQuestion {
    BenchQuestion {
        category: category.to_string(),
        name: name.to_string(),
        prompt: prompt.to_string(),
        answer: answer.to_string(),
        match_mode: mode.clone(),
        source: QuestionSource::Builtin,
    }
}

/// 题库类别定义（用于交互展示与默认勾选）
pub struct CategoryInfo {
    pub key: &'static str,
    pub label: &'static str,
    pub reference: &'static str,
}

pub const CATEGORIES: &[CategoryInfo] = &[
    CategoryInfo { key: "math", label: "数学推理", reference: "GSM8K" },
    CategoryInfo { key: "logic", label: "逻辑推理", reference: "BIG-bench Logic" },
    CategoryInfo { key: "code", label: "代码能力", reference: "HumanEval" },
    CategoryInfo { key: "reasoning", label: "常识推理", reference: "ARC-Challenge" },
];

#[cfg(test)]
mod tests {
    use super::*;

    fn q(mode: MatchMode, answer: &str) -> BenchQuestion {
        BenchQuestion {
            category: "test".to_string(),
            name: "t".to_string(),
            prompt: "p".to_string(),
            answer: answer.to_string(),
            match_mode: mode,
            source: QuestionSource::Builtin,
        }
    }

    #[test]
    fn numeric_extract_and_compare() {
        let question = q(MatchMode::Numeric, "42");
        assert_eq!(judge(&question, "答案是 42"), JudgeResult::Pass);
        assert_eq!(judge(&question, "42.0"), JudgeResult::Pass);
        assert_eq!(judge(&question, "答案是 43"), JudgeResult::Fail);
        assert_eq!(judge(&question, "无法计算"), JudgeResult::Fail);
    }

    #[test]
    fn numeric_negative_and_decimal() {
        let question = q(MatchMode::Numeric, "-3.5");
        assert_eq!(judge(&question, "结果是 -3.5"), JudgeResult::Pass);
        assert_eq!(judge(&question, "3.5"), JudgeResult::Fail);
    }

    #[test]
    fn contains_match() {
        let question = q(MatchMode::Contains, "光合作用");
        assert_eq!(judge(&question, "植物通过光合作用转化能量"), JudgeResult::Pass);
        assert_eq!(judge(&question, "呼吸作用"), JudgeResult::Fail);
    }

    #[test]
    fn exact_match_with_normalization() {
        let question = q(MatchMode::Exact, "是");
        assert_eq!(judge(&question, "是"), JudgeResult::Pass);
        assert_eq!(judge(&question, " 是 "), JudgeResult::Pass);
        assert_eq!(judge(&question, "否"), JudgeResult::Fail);
    }

    #[test]
    fn exact_ignores_whitespace_and_fullwidth() {
        let question = q(MatchMode::Exact, "hello world");
        assert_eq!(judge(&question, "hello   world"), JudgeResult::Pass);
    }

    #[test]
    fn regex_match() {
        let question = q(MatchMode::Regex, r"\d{3}-\d{4}");
        assert_eq!(judge(&question, "编号是 123-4567"), JudgeResult::Pass);
        assert_eq!(judge(&question, "编号是 12-4567"), JudgeResult::Fail);
    }

    #[test]
    fn regex_invalid_pattern() {
        let question = q(MatchMode::Regex, "[invalid");
        assert!(matches!(judge(&question, "anything"), JudgeResult::Unknown(_)));
    }

    #[test]
    fn missing_answer_is_unknown() {
        let question = q(MatchMode::Contains, "");
        assert!(matches!(judge(&question, "anything"), JudgeResult::Unknown(_)));
    }

    #[test]
    fn builtin_questions_well_formed() {
        let qs = builtin_questions();
        assert!(qs.len() >= 40);
        for q in &qs {
            assert!(!q.category.is_empty(), "题目 {} 缺少分类", q.name);
            assert!(!q.prompt.is_empty(), "题目 {} 缺少提示词", q.name);
            assert!(!q.answer.is_empty(), "题目 {} 缺少答案", q.name);
        }
    }
}