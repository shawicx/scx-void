pub mod bun;
pub mod fnm;
#[allow(clippy::module_inception)] // 与 setup/node 目录下的 node.rs 同名,按计划保留
pub mod node;
pub mod pnpm;
