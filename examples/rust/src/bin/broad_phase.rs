//! 示例 2：SAP broad phase —— 用 body 的 AABB 找出候选对。
//!
//! 演示 `gvpe-collision` 的真实可调用入口：
//! - `broad_phase`：1D Sweep-and-Prune，返回 `i < j` 的候选对
//! - `bvh_broad_phase`：BVH 版本（同样接收 `&[Aabb]`）
//!
//! `BodyIndex` 是 `u32` 别名（`gvpe-collision` 内部定义），与
//! `gvpe_core::BodyHandle` **不是**同一类型 —— broad phase 只做整数索引，
//! 索引 → 句柄的映射由 runtime / solver 负责。
//!
//! 期望输出：3 个 AABB 中只有 (0, 1) 一对在 X 轴上重叠 → 输出 1 对。

use gvpe_collision::broad_phase;
use gvpe_math::{Aabb, Vec3};

fn aabb(min: Vec3, max: Vec3) -> Aabb {
    Aabb::new(min, max)
}

fn main() {
    // body 0 与 body 1 在 X 轴上重叠（[0,1] 与 [0.5,1.5]）。
    // body 2 孤立在远处。
    let bodies = [
        aabb(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0)),
        aabb(Vec3::new(0.5, 0.0, 0.0), Vec3::new(1.5, 1.0, 1.0)),
        aabb(Vec3::new(10.0, 0.0, 0.0), Vec3::new(11.0, 1.0, 1.0)),
    ];

    let pairs = broad_phase(&bodies);
    println!("body 数: {}", bodies.len());
    println!("候选对数: {}", pairs.len());
    for (i, j) in &pairs {
        println!("  ({i}, {j})  AABB min = {:?}", bodies[*i as usize].min);
    }

    assert_eq!(pairs.len(), 1, "本例应恰好命中 (0, 1) 一对");
    assert_eq!(pairs[0], (0, 1));
    println!("\nOK: broad phase 命中 (0, 1)");
}
