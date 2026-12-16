pub mod poetry;
#[allow(clippy::module_inception)] // 与 setup/python 目录下的 python.rs 同名,按计划保留
pub mod python;
pub mod ruff;
pub mod uv;
