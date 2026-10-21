//! `gvpe-scheduler` 集成回归：4 阶段调度语义（黑盒，只经 crate 的 `pub` API）。
//!
//! ## 为什么需要这份文件
//!
//! 本 crate 此前**没有任何集成测试文件** —— 全部覆盖都住在 `src/tests.rs`，
//! 那是 crate 内部的兄弟模块，能直接摸到 `use crate::stage::...` 这类私有路径。
//! 本文件把同一批契约从**外部**（`tests/`，只经 `pub use` 导出的符号）再验一遍，
//! 钉住的是调用方真正依赖的那部分：
//!
//! 1. **阶段推进顺序**：`Predict → Collision → Solver → Integrate` 严格串行，
//!    不多不少各一次；
//! 2. **依赖满足**：4 个阶段拿到的是**同一份** island 集合（逐句柄相等、逐位相等）
//!    —— MVP 的「阶段依赖」是靠顺序执行兑现的，那么「后一阶段看到的输入就是前一阶段
//!    的输出」这条依赖在 API 上必须表现为**同一份 island 列表**；
//! 3. **异常传播**：任一阶段失败即短路返回，后续阶段**不得**被调用；
//! 4. **缺阶段**：未安装的阶段报 `MissingStage`（而不是 panic 或静默跳过）；
//! 5. **统计口径**：`processed` / `skipped` 是 4 阶段之和，`stages_completed`
//!    只在阶段成功后 +1；
//! 6. **确定性**：同一输入重复 `run` 得到逐字段相等的统计与同样的调用序列。
//!
//! ## 与 `src/tests.rs` 的分工
//!
//! `src/tests.rs` 测的是 crate 内部构造（`crate::job::JobId::new_for_test` 等
//! 仅 `#[cfg(test)]` 可见的符号）；本文件只测**外部可见**的契约面。两者不重复。

// 测试辅助函数不必是 `const`（与 `gvpe-island` 的 crate 级 allow 对齐）。
#![allow(clippy::missing_const_for_fn)]

use std::cell::RefCell;
use std::rc::Rc;

use gvpe_core::IslandHandle;
use gvpe_scheduler::{
    max_concurrent_stages, JobHandle, JobId, JobKind, ScheduleError, Scheduler, SchedulerStats,
    Stage, StageKind, StageOutput, WorkerPool, WorkerPoolBuilder,
};

/// 阶段调用顺序日志。
type Log = Rc<RefCell<Vec<StageKind>>>;
/// 每个阶段各自收到的 island 编号序列。
type Seen = Rc<RefCell<Vec<Vec<u32>>>>;

/// 记录调用顺序与每次收到的 island 集合的 spy stage。
///
/// `Rc` + `RefCell` 是必需的：`Stage::run` 收 `&mut self`，而 spy 需要把
/// 「谁被调用了、拿到了什么」写回调用方持有的共享记录里。
struct SpyStage {
    kind: StageKind,
    log: Log,
    seen: Seen,
    out: StageOutput,
}

impl SpyStage {
    /// 构造 spy stage。
    fn new(kind: StageKind, log: &Log, seen: &Seen, out: StageOutput) -> Self {
        Self {
            kind,
            log: Rc::clone(log),
            seen: Rc::clone(seen),
            out,
        }
    }
}

impl Stage for SpyStage {
    fn kind(&self) -> StageKind {
        self.kind
    }

    fn run(&mut self, islands: &[IslandHandle]) -> StageOutput {
        self.log.borrow_mut().push(self.kind);
        self.seen
            .borrow_mut()
            .push(islands.iter().map(|h| h.u32).collect());
        self.out
    }
}

/// 装 4 个 spy stage（每个阶段输出 `StageOutput::ok(0)`）的调度器。
fn scheduler_with_spies(log: &Log, seen: &Seen) -> Scheduler {
    let mut sched = Scheduler::new();
    for kind in StageKind::ALL {
        sched.install_stage(Box::new(SpyStage::new(kind, log, seen, StageOutput::ok(0))));
    }
    sched
}

/// 造 `n` 个 island 句柄（从 1 开始；`IslandHandle(0)` 是 `INVALID`，不用于本组测试）。
fn islands(n: u32) -> Vec<IslandHandle> {
    (1..=n).map(IslandHandle::new).collect()
}

/// 4 个阶段的预期调用顺序。
const EXPECTED_ORDER: [StageKind; 4] = [
    StageKind::Predict,
    StageKind::Collision,
    StageKind::Solver,
    StageKind::Integrate,
];

#[test]
fn four_stages_run_in_the_declared_dependency_order() {
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let seen: Seen = Rc::new(RefCell::new(Vec::new()));
    let mut sched = scheduler_with_spies(&log, &seen);

    let stats = sched.run(&islands(3)).expect("4 阶段齐备时必须成功");

    assert_eq!(
        *log.borrow(),
        EXPECTED_ORDER.to_vec(),
        "调度顺序必须严格是 Predict → Collision → Solver → Integrate"
    );
    assert_eq!(stats.stages_completed, 4);
    assert_eq!(stats.stages_failed, 0);
}

#[test]
fn every_stage_receives_the_same_island_set() {
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let seen: Seen = Rc::new(RefCell::new(Vec::new()));
    let mut sched = scheduler_with_spies(&log, &seen);

    let input = islands(4);
    sched.run(&input).expect("run");

    let seen = seen.borrow().clone();
    assert_eq!(seen.len(), 4, "4 个阶段都必须被调用一次");
    for (idx, received) in seen.iter().enumerate() {
        assert_eq!(
            received.as_slice(),
            &[1, 2, 3, 4],
            "第 {idx} 个阶段（{:?}）拿到的 island 集合必须与输入逐位相同",
            EXPECTED_ORDER[idx]
        );
    }
}

#[test]
fn a_failing_stage_short_circuits_the_remaining_stages() {
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let seen: Seen = Rc::new(RefCell::new(Vec::new()));
    let mut sched = Scheduler::new();
    for kind in StageKind::ALL {
        let out = if kind == StageKind::Solver {
            StageOutput::failed()
        } else {
            StageOutput::ok(0)
        };
        sched.install_stage(Box::new(SpyStage::new(kind, &log, &seen, out)));
    }

    let err = sched.run(&islands(2)).expect_err("Solver 失败必须上报");

    assert_eq!(
        err,
        ScheduleError::StageFailed {
            kind: StageKind::Solver
        },
        "失败必须以 StageFailed {{ kind }} 的形态上报，失败阶段本身要能被指名"
    );
    assert_eq!(
        *log.borrow(),
        vec![StageKind::Predict, StageKind::Collision, StageKind::Solver],
        "Solver 失败后 Integrate **不得**被调用（异常必须传播而不是被吞掉）"
    );
}

#[test]
fn every_missing_stage_is_reported_by_its_own_kind() {
    for (omit_idx, omitted) in StageKind::ALL.iter().enumerate() {
        let log: Log = Rc::new(RefCell::new(Vec::new()));
        let seen: Seen = Rc::new(RefCell::new(Vec::new()));
        let mut sched = Scheduler::new();
        for (idx, kind) in StageKind::ALL.iter().enumerate() {
            if idx == omit_idx {
                continue;
            }
            sched.install_stage(Box::new(SpyStage::new(
                *kind,
                &log,
                &seen,
                StageOutput::ok(0),
            )));
        }

        let err = sched.run(&islands(1)).expect_err("缺阶段必须报错");

        assert_eq!(
            err,
            ScheduleError::MissingStage(*omitted),
            "缺 {omitted:?} 时必须指名 {omitted:?}，不能报成别的阶段"
        );
        assert!(
            !sched.has_stage(*omitted),
            "{omitted:?} 未安装时 has_stage 必须为 false"
        );
    }
}

#[test]
fn stats_sum_island_counts_across_the_four_stages() {
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let seen: Seen = Rc::new(RefCell::new(Vec::new()));
    let mut sched = Scheduler::new();
    let outputs = [
        StageOutput::ok(2),
        StageOutput::all_skipped(1),
        StageOutput::ok(3),
        StageOutput::ok(1),
    ];
    for (kind, out) in StageKind::ALL.iter().zip(outputs.iter()) {
        sched.install_stage(Box::new(SpyStage::new(*kind, &log, &seen, *out)));
    }

    let stats = sched.run(&islands(4)).expect("run");

    assert_eq!(
        stats.total_islands_processed, 6,
        "processed = 2 + 0 + 3 + 1"
    );
    assert_eq!(stats.total_islands_skipped, 1, "skipped = 0 + 1 + 0 + 0");
    assert_eq!(stats.stages_completed, 4);
    assert_eq!(stats.stages_failed, 0);
    assert_eq!(
        stats,
        SchedulerStats::all_ok(6, 1),
        "真实 run 的统计必须与 all_ok 工厂的字段逐个相等"
    );
}

#[test]
fn repeated_runs_are_deterministic() {
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let seen: Seen = Rc::new(RefCell::new(Vec::new()));
    let mut sched = scheduler_with_spies(&log, &seen);

    let first = sched.run(&islands(5)).expect("第一次 run");
    let second = sched.run(&islands(5)).expect("第二次 run");

    assert_eq!(first, second, "同一输入重复 run 必须得到逐字段相等的统计");
    assert_eq!(
        *log.borrow(),
        [EXPECTED_ORDER.to_vec(), EXPECTED_ORDER.to_vec(),].concat(),
        "两轮 run 的调用序列必须都是 Predict → Collision → Solver → Integrate"
    );
}

#[test]
fn install_stage_replaces_and_take_stage_removes() {
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let seen: Seen = Rc::new(RefCell::new(Vec::new()));
    let mut sched = Scheduler::new();

    // 覆盖安装：第二次装的 Predict 必须顶掉第一次。
    sched.install_stage(Box::new(SpyStage::new(
        StageKind::Predict,
        &log,
        &seen,
        StageOutput::ok(7),
    )));
    sched.install_stage(Box::new(SpyStage::new(
        StageKind::Predict,
        &log,
        &seen,
        StageOutput::ok(9),
    )));
    assert!(sched.has_stage(StageKind::Predict));

    // 取出即移除：此后该槽位空缺。
    let taken = sched.take_stage(StageKind::Predict);
    assert!(taken.is_some(), "已安装的阶段必须能取回");
    assert!(
        !sched.has_stage(StageKind::Predict),
        "take_stage 之后该槽位必须为空"
    );

    let err = sched
        .run(&islands(1))
        .expect_err("Predict 已被取走，必须报缺阶段");
    assert_eq!(err, ScheduleError::MissingStage(StageKind::Predict));
}

#[test]
fn an_empty_island_set_still_runs_all_four_stages() {
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let seen: Seen = Rc::new(RefCell::new(Vec::new()));
    let mut sched = scheduler_with_spies(&log, &seen);

    let stats = sched.run(&[]).expect("空 island 集合是合法输入");

    assert_eq!(
        *log.borrow(),
        EXPECTED_ORDER.to_vec(),
        "空 island 集合下 4 个阶段仍必须各跑一次（阶段推进不依赖 island 数量）"
    );
    assert_eq!(stats.stages_completed, 4);
    assert_eq!(stats.total_islands_processed, 0);
    assert_eq!(stats.total_islands_skipped, 0);
    for received in seen.borrow().iter() {
        assert!(received.is_empty(), "空输入必须原样传到阶段里");
    }
}

#[test]
fn worker_pool_stays_sequential_whatever_worker_count_is_configured() {
    let pool = WorkerPoolBuilder::new().worker_count(8).build();
    assert_eq!(pool.worker_count(), 1, "MVP 实装只有 1 个 worker");
    assert!(pool.is_sequential(), "MVP 实装是顺序池");
    assert_eq!(pool.configured_workers(), 8, "用户配置的 worker 数只作记录");
    assert_eq!(
        max_concurrent_stages(),
        4,
        "4 阶段全 fan-out 的理论峰值就是 4"
    );
}

#[test]
fn job_handles_are_placeholders_until_parallelism_lands() {
    assert!(JobHandle::INVALID.is_invalid());
    assert!(JobId::INVALID.is_invalid());
    assert_eq!(
        JobHandle::INVALID.kind,
        JobKind::Stage(StageKind::Predict),
        "无效句柄的 kind 占位值是公开契约的一部分"
    );
}
