//! 安装计划:依赖闭包 + 拓扑排序(纯函数,可单测)。

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::errors::ScxVoidError;

use super::installer::{InstallStep, Installer};

/// 安装计划
#[derive(Debug, Clone)]
pub struct InstallPlan {
    /// 按拓扑序排列的注册表下标(依赖在前)
    pub steps: Vec<usize>,
    /// 其中自动补全的依赖(steps 的子集)
    pub added: Vec<usize>,
}

/// 组件的有效依赖(声明依赖 + 当前平台为 Brew 步骤时的隐式 homebrew 依赖)。
///
/// 未知依赖返回 Err;隐式 homebrew 依赖仅在注册表中存在 homebrew 时加入。
fn effective_deps(
    installer: &dyn Installer,
    id_to_idx: &HashMap<&str, usize>,
) -> Result<Vec<usize>, ScxVoidError> {
    let mut deps = Vec::new();
    for dep in installer.depends_on() {
        let idx = id_to_idx.get(dep).copied().ok_or_else(|| {
            ScxVoidError::GeneralError(format!("组件 {} 声明了未知依赖: {}", installer.name(), dep))
        })?;
        deps.push(idx);
    }
    if matches!(installer.steps().current(), InstallStep::Brew { .. }) {
        if let Some(&idx) = id_to_idx.get("homebrew") {
            deps.push(idx);
        }
    }
    Ok(deps)
}

/// 由选中的下标生成安装计划。
///
/// - 依赖在完整注册表上求闭包(选中项之外的一律记为自动补全);
/// - Kahn 拓扑排序,就绪集合按注册下标最小优先,保证结果确定;
/// - 循环依赖 / 未知依赖 / 越界 / 重复选择报错。
pub fn build_plan(
    installers: &[Box<dyn Installer>],
    selected: &[usize],
) -> Result<InstallPlan, ScxVoidError> {
    // 1. 校验选择
    let mut seen = HashSet::new();
    for &idx in selected {
        if idx >= installers.len() {
            return Err(ScxVoidError::GeneralError(format!("组件下标越界: {}", idx)));
        }
        if !seen.insert(idx) {
            return Err(ScxVoidError::GeneralError(format!(
                "重复选择组件: {}",
                installers[idx].name()
            )));
        }
    }

    // 2. id → 下标
    let mut id_to_idx: HashMap<&str, usize> = HashMap::new();
    for (idx, inst) in installers.iter().enumerate() {
        if id_to_idx.insert(inst.id(), idx).is_some() {
            return Err(ScxVoidError::GeneralError(format!(
                "组件 ID 重复: {}",
                inst.id()
            )));
        }
    }

    // 3. 依赖闭包(BFS;含隐式 homebrew 依赖)
    let mut closure = Vec::new();
    let mut in_closure = seen.clone();
    let mut added_set: HashSet<usize> = HashSet::new();
    let mut queue: Vec<usize> = selected.to_vec();
    while let Some(idx) = queue.pop() {
        for dep_idx in effective_deps(installers[idx].as_ref(), &id_to_idx)? {
            if in_closure.insert(dep_idx) {
                added_set.insert(dep_idx);
                queue.push(dep_idx);
            }
        }
        closure.push(idx);
    }

    // 4. 拓扑排序(Kahn;仅统计闭包内的依赖边)
    let node_set: HashSet<usize> = closure.iter().copied().collect();
    let mut pending: HashMap<usize, usize> = HashMap::new();
    let mut dependents: HashMap<usize, Vec<usize>> = HashMap::new();
    for &idx in &node_set {
        let deps: HashSet<usize> = effective_deps(installers[idx].as_ref(), &id_to_idx)?
            .into_iter()
            .filter(|d| node_set.contains(d))
            .collect();
        pending.insert(idx, deps.len());
        for d in deps {
            dependents.entry(d).or_default().push(idx);
        }
    }

    let mut steps = Vec::with_capacity(node_set.len());
    let mut ready: BTreeSet<usize> = node_set
        .iter()
        .copied()
        .filter(|i| pending[i] == 0)
        .collect();
    while let Some(&idx) = ready.iter().next() {
        ready.remove(&idx);
        steps.push(idx);
        if let Some(children) = dependents.get(&idx) {
            for &child in children {
                let count = pending.get_mut(&child).unwrap();
                *count -= 1;
                if *count == 0 {
                    ready.insert(child);
                }
            }
        }
    }
    if steps.len() != node_set.len() {
        return Err(ScxVoidError::GeneralError(
            "组件依赖存在循环,无法生成安装计划".to_string(),
        ));
    }

    let added: Vec<usize> = steps
        .iter()
        .copied()
        .filter(|i| added_set.contains(i))
        .collect();
    Ok(InstallPlan { steps, added })
}
