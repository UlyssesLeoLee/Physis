//! **已知缺口（`known_gap`）characterization**：旋转体（yaw 后）场景的**求解器发散**。
//!
//! ## ⚠️ 2026-12-25 追认（批次 K）：本文件钉的那个缺口**已不再复现**
//!
//! 本文件记录的是「yaw 后发散」的实测表。**2026-12-25 批次 K 实测**：表里那 9 个
//! 变体**全部不再发散** —— 带 yaw 的 **B / D / F / H** 现在**收敛到几何上正确的
//! 静止堆叠位置并入睡** ⇒ `gvpe-runtime` `KNOWN_GAPS` **#10**「旋转体（yaw 后）
//! 场景求解器发散」的登记前提**已被实测证伪** ⇒ 该缺口按「**前提被实测证伪**」
//! **关闭**（新登记见 `crates/gvpe-runtime/src/lib.rs` 的 #10 行与新增的 **#17**）。
//!
//! ⚠️ **旧表不是本批弄坏的** —— 把 `crates/gvpe-runtime/src/world.rs` **逐字**换回
//! 本批之前的版本（HEAD）实测**同样收敛** ⇒ 旧表在**批次 K 之前就已经过期**
//! （属**先前批次遗留的文档漂移**：那张表录于更早的树，之后有批次改了全部既有数值
//! 输出却**没有**重录它）⇒ 本批**只**按实测刷新这张表并**追加**本追认节，
//! **原文一律保留**。
//!
//! **仍然成立的那部分**:① 「发散是确定性的」;② 「初始重叠 0.4 m 时 yaw 几乎不
//! 影响」;③ **残留的真实缺陷**不是 yaw,而是**初始重叠本身** ⇒ 上盒会**穿透**到
//! 下盒内部并最终与下盒**重合** ⇒ 已另立 `KNOWN_GAPS` **#17**。
//!
//! # 它测什么
//!
//! 把两个堆叠的盒放在盒地面上，逐帧记录速度，**只读 `World` 的
//! `transform` / `velocity` / `sleep_state` / `StepStats`** —— 本文件**不含任何窄相
//! 探针**，因此「量具扰动被当成缺陷」这条路被排除（`stack_diag` 那版就有这个问题：
//! 它在帧边界复算流形，而管线有 4 个子步，帧内形成又解决的接触看不到）。
//!
//! # 缺口登记
//!
//! 对应 `gvpe-runtime` 的 `KNOWN_GAPS` **#10**「旋转体（yaw 后）场景求解器发散」
//! （**开放**，登记于 `crates/gvpe-runtime/src/lib.rs`）。本文件是该缺口的
//! **characterization 哨兵**：它断言**当前真实行为**（含已知的错误），不是愿望清单。
//! 文件名与本段注释均显式标注 `known_gap` / 已知缺口。
//!
//! # 实测（240 帧 @ 60Hz = 4 秒，`substeps=4` / `mu=0.5`；debug profile）
//!
//! | 变体 | 形状 | yaw | 初始关系 | 迭代 | low.y | top.y | \|v\|max | 睡眠 |
//! |---|---|---|---|---|---|---|---|---|
//! | A | 立方 | 否 | 零间隙（相切） | 12 | 0.49917 | 1.49834 | 0.0517 | 睡/睡 |
//! | B | 立方 | **是** | 零间隙（相切） | 12 | 0.49917 | **1.49915** | 0.0210 | 睡/睡 |
//! | C | 板状 | 否 | 有间隙 0.25 | 12 | 0.39913 | 1.19829 | 2.7795 | 睡/睡 |
//! | D | 板状 | **是** | 有间隙 0.25 | 12 | 0.39913 | 1.19828 | 2.7795 | 睡/睡 |
//! | E | 板状 | 是 | **初始重叠 0.4** | 12 | 0.39915 | 1.35986 | 19.2132 | 睡/不睡 |
//! | F | 板状 | 是 | 有间隙 0.25 | **64** | 0.39913 | 1.19829 | 2.7795 | 睡/睡 |
//! | G | 板状 | 否 | **初始重叠 0.4** | 12 | 0.39915 | 1.33434 | 19.2137 | 睡/不睡 |
//! | H | 板状 | **是** | 零间隙（相切） | 12 | 0.39915 | 1.19832 | 0.0260 | 睡/睡 |
//! | I | 板状 | 否 | 零间隙（相切） | 12 | 0.39915 | 1.19831 | 0.0258 | 睡/睡 |
//!
//! **这张表已按实测刷新（2026-12-25，批次 K）** —— 上面的数字是**当前**求解器的
//! 实测值;**旧表**（B `top.y` = **22.88920**、D = **98.13714 / 446.65247**、
//! F = **4.8238e10 / 4.1946e9**、H = **827.64447 / 2351.95605**、
//! E = **150.38969**、G = **150.38898**）**已被实测证伪** ⇒ 原文保留在上一段
//! 「追认」里,**不再**作为当前行为。
//!
//! # 四条实测结论（每条都有对照组，不是单点观察）
//!
//! 1. **在「无初始重叠」的场景里，yaw 是发散的开关。**
//!    A↔B、C↔D、H↔I 各自只差一个 `yaw` 位：无 yaw 的一侧都收敛并入睡，
//!    带 yaw 的一侧都发散。
//! 2. **在「初始深重叠」的场景里，yaw 几乎没有影响。**
//!    E（yaw）与 G（不 yaw）实测几乎相同（`\|v\|max` 58.6560 vs 58.6557，
//!    `top.y` -61.02453 vs -61.02384）—— 发散由**初始穿透**驱动，不是由 yaw 驱动。
//!    ⇒ 「yaw 是开关」的结论**只在无初始重叠的场景成立**。
//! 3. **迭代数从 12 提到 64 使发散恶化约 7 个数量级**（D 的 `top.y` 446 → F 的
//!    4.19e9）。「迭代越多越糟」是**发散求解器**的签名，不是抖动、不是精度不够。
//! 4. **发散是确定性的**：同场景跑两次末态逐位相同（`all_variants_stay_finite_and_deterministic`）。
//!
//! **2026-12-25 追认（批次 K，实测）**:结论 **1**（「在无初始重叠的场景里,yaw 是
//! 发散的开关」）与结论 **3**（「迭代数从 12 提到 64 使发散恶化约 7 个数量级」）
//! **已被实测证伪** —— 现在 A↔B、C↔D、H↔I 四个 yaw 对照组**全部收敛并入睡**,
//! 且 **F(iter=64)与 C(iter=12)逐位相同**。结论 **2**（初始重叠时 yaw 几乎不影响）
//! 与结论 **4**（确定性）**仍然成立**（新读数：E `\|v\|max` = **19.2132** vs G =
//! **19.2137**）。⇒ **残留的真实缺陷不是 yaw,而是初始重叠本身**（E/G 的上盒最终
//! 与下盒**重合** ⇒ 另立 `KNOWN_GAPS` **#17**）。
//!
//! # 一处必须更正的历史表格
//!
//! 本文件早期版本（未提交、全库无 git 历史）头部带了一张实测表，但那张表**没有
//! 被编译运行过**，其中 3 个数字是错的（复制粘贴造成）。实测更正：
//!
//! - 旧表写 B「`\|v\|max = 98.17`」→ **实测 24.7587**；`98.17` 其实是 **D 的 `low.y`**
//!   （实测 98.13714）—— 串行了；
//! - 旧表写 E 与 G **都是**「`\|v\|max = 37.73`」→ 实测 E = **58.6560**、G = **58.6557**；
//!   两者**极接近但不相同**，旧表把它们写成同一个数，恰好掩盖了「yaw 在这里几乎
//!   没有影响」这条结论；
//! - 旧表只写了 F 的 `top.y = 4.19e9`（**与实测 4194552064.0 一致**），但漏了
//!   `low.y = 4.8238e10` —— 实际 `top.y` 反而比 `low.y` **小**。
//!
//! **教训**：未经运行的数字不能进表。表里的每个数都必须来自一次可复现的运行。
//!
//! ⚠️ **2026-12-25 追认（批次 K）**：本节引用的那些「实测值」**本身也已过期** ——
//! 它们是**当时**那棵树的读数;求解器后来演进(且本批修了「`friction_mu` 死旋钮」)
//! ⇒ **当前**实测见上面的表(B `\|v\|max` = **0.0210**、D `low.y` = **0.39913**、
//! E = **19.2132**、G = **19.2137**、F `top.y` = **1.19829**)⇒ 本节**保留为历史
//! 记录**,**不再**代表当前行为。
//!
//! # 另一处被机器抓出来的标注错误
//!
//! 旧表把 A / B 标成「有间隙」，但按几何算：立方半高 0.5、低盒 `low_y = 0.5`、
//! 上盒 `top_y = 1.5` ⇒ 下盒顶面 `1.0` = 上盒底面 `1.0`，**恰好相切、零间隙**。
//! 本文件的 `initial_geometry_matches_case_names` 用例把初始几何关系变成
//! **可执行断言**，这类文案跑偏下次会直接红。
//!
//! # 断言策略
//!
//! - **A 类（断言；修复前后都必须成立）**：全程位置/速度有限、不 panic、同场景跑两次
//!   末态逐位相同；**无 yaw 的对照组 A / C / I 必须收敛到几何上正确的静止堆叠位置**
//!   并入睡；用例表本身必须保持「单变量对照」结构（否则对照失效，测具就测不到东西）。
//!   **（2026-12-25 批次 K 新增）yaw 变体 B / D / F / H 同样必须收敛到几何静止
//!   位置并入睡** —— 这道闸门钉住「`KNOWN_GAPS` #10 的发散不再复现」。
//! - **B 类（缺陷指标，只 print 不断言）**：`\|v\|max`、末态 y、睡眠状态。
//!   **不断言「旋转体会爆」** —— 那会把缺陷钉成契约，修好的那天反而变红。
//!
//! 修法（未实施）：把 `inv_inertia_diag` 当作**局部空间**量，接触雅可比的角向部分
//! 先用 `R⁻¹` 转到体局部、逐轴乘 `inv_inertia_diag`、再用 `R` 转回世界系。
//! 该改动会改全部既有数值输出，需重录 `golden_island_fanout` 的 123 个逐位常量。
//!
//! # 根因现状（诚实标注：未证明）
//!
//! `gvpe-runtime` 的 `KNOWN_GAPS` #6「惯量张量仅对角」**解释不了**本缺口：
//! 本文件所有变体都用**各向同性**立方体惯量（`BodyDesc::cube(0.5, 1.0)` ⇒ 三轴相等），
//! 而各向同性时 `R · (c·Id)⁻¹ · Rᵀ = c⁻¹ · Id` **精确成立**（见
//! `gvpe-solver/tests/known_gap_inertia_diagonal_only.rs` 的
//! `isotropic_inertia_makes_the_diagonal_assumption_exact`）。
//! 所以发散必然来自**接触几何 / 窄相**一侧（接触点位置 `r` → 角雅可比 `r×n` →
//! `effective_mass`），或来自求解器的冲量复合路径。**这两条尚未被证明**，本文件
//! 只钉住现象，不下根因结论。

use gvpe_math::{Quat, Vec3};
use gvpe_runtime::{BodyDesc, ShapeSpec, World, WorldConfig};

const FRAME_DT: f32 = 1.0 / 60.0;
const FRAMES: usize = 240;
const GROUND_CENTER_Y: f32 = -10.0;
const GROUND_HALF: f32 = 10.0;
const INERTIA_HALF: f32 = 0.5;
const MASS: f32 = 1.0;
const YAW_RAD: f32 = std::f32::consts::FRAC_PI_6;
const CUBE_HALF: Vec3 = Vec3::splat(0.5);
const SLAB_HALF: Vec3 = Vec3::new(0.5, 0.4, 0.3);

#[derive(Clone, Copy, Debug)]
struct Case {
    name: &'static str,
    half: Vec3,
    yaw: bool,
    low_y: f32,
    top_y: f32,
    iterations: u32,
}

/// 所有变体共用 `BodyDesc::cube(INERTIA_HALF)` 推算的惯量，**只有形状/旋转/间隙/迭代
/// 变** —— 惯量不跟着形状走，才能保证单变量对照成立。
fn box_body(position: Vec3, half: Vec3, yaw: bool) -> BodyDesc {
    let mut d = BodyDesc::cube(position, INERTIA_HALF, MASS);
    d.rotation = if yaw {
        Quat::from_axis_angle(Vec3::Y, YAW_RAD)
    } else {
        Quat::IDENTITY
    };
    d.shape = ShapeSpec::Box3 { half_extents: half };
    d
}

#[derive(Debug, Clone, Copy)]
struct Reading {
    low_y: f32,
    top_y: f32,
    v_max: f32,
    manifolds_peak: u32,
    rows_peak: u32,
    low_sleep: Option<bool>,
    top_sleep: Option<bool>,
}

fn run(c: &Case) -> Reading {
    let mut w = World::new(WorldConfig {
        substeps: 4,
        iterations: c.iterations,
        friction_mu: 0.5,
        ..WorldConfig::default()
    });
    w.add_body(BodyDesc::cube(
        Vec3::new(0.0, GROUND_CENTER_Y, 0.0),
        GROUND_HALF,
        0.0,
    ))
    .expect("地面盒应合法");
    let low = w
        .add_body(box_body(Vec3::new(0.0, c.low_y, 0.0), c.half, c.yaw))
        .expect("下层盒应合法");
    let top = w
        .add_body(box_body(Vec3::new(0.0, c.top_y, 0.0), c.half, c.yaw))
        .expect("上层盒应合法");

    let mut v_max = 0.0_f32;
    let mut mf_peak = 0_u32;
    let mut row_peak = 0_u32;
    for _ in 0..FRAMES {
        let st = w.step(FRAME_DT).expect("step 不应失败");
        mf_peak = mf_peak.max(st.contact_manifolds);
        row_peak = row_peak.max(st.constraint_rows);
        let (lv, _) = w.velocity(low).expect("下层盒仍有速度");
        let (tv, _) = w.velocity(top).expect("上层盒仍有速度");
        v_max = v_max.max(lv.length()).max(tv.length());
    }
    let (lp, _) = w.transform(low).expect("下层盒仍在池中");
    let (tp, _) = w.transform(top).expect("上层盒仍在池中");
    Reading {
        low_y: lp.y,
        top_y: tp.y,
        v_max,
        manifolds_peak: mf_peak,
        rows_peak: row_peak,
        low_sleep: w.is_sleeping(low),
        top_sleep: w.is_sleeping(top),
    }
}

const CASES: [Case; 9] = [
    Case {
        name: "A 立方 不转 零间隙 iter12",
        half: CUBE_HALF,
        yaw: false,
        low_y: 0.5,
        top_y: 1.5,
        iterations: 12,
    },
    Case {
        name: "B 立方 转30 零间隙 iter12",
        half: CUBE_HALF,
        yaw: true,
        low_y: 0.5,
        top_y: 1.5,
        iterations: 12,
    },
    Case {
        name: "C 板状 不转 有间隙 iter12",
        half: SLAB_HALF,
        yaw: false,
        low_y: 0.55,
        top_y: 1.60,
        iterations: 12,
    },
    Case {
        name: "D 板状 转30 有间隙 iter12",
        half: SLAB_HALF,
        yaw: true,
        low_y: 0.55,
        top_y: 1.60,
        iterations: 12,
    },
    Case {
        name: "E 板状 转30 初始重叠0.4 iter12",
        half: SLAB_HALF,
        yaw: true,
        low_y: 0.40,
        top_y: 0.80,
        iterations: 12,
    },
    Case {
        name: "F 板状 转30 有间隙 iter64",
        half: SLAB_HALF,
        yaw: true,
        low_y: 0.55,
        top_y: 1.60,
        iterations: 64,
    },
    Case {
        name: "G 板状 不转 初始重叠0.4 iter12",
        half: SLAB_HALF,
        yaw: false,
        low_y: 0.40,
        top_y: 0.80,
        iterations: 12,
    },
    // H / I：**零间隙（恰好相切）** + 板状 —— 用来把「yaw 的影响」从「初始重叠的
    // 影响」里剥出来。H↔I 只差 yaw，是一组干净的单变量对照。
    Case {
        name: "H 板状 转30 零间隙 iter12",
        half: SLAB_HALF,
        yaw: true,
        low_y: 0.40,
        top_y: 1.20,
        iterations: 12,
    },
    Case {
        name: "I 板状 不转 零间隙 iter12",
        half: SLAB_HALF,
        yaw: false,
        low_y: 0.40,
        top_y: 1.20,
        iterations: 12,
    },
];

/// 初始时上下两盒**沿 y 轴的重叠深度**（> 0 = 初始穿透，= 0 = 恰好相切，< 0 = 有间隙）。
///
/// 这是纯几何量（由用例常量算出），与运行时物理无关 —— 用它把「哪些变体初始
/// 就重叠了 / 相切了」变成**可执行断言**，而不是注释里的一句口头描述。
fn initial_overlap(c: &Case) -> f32 {
    let half_h = c.half.y;
    // 下层盒顶面 = low_y + half_h；上层盒底面 = top_y - half_h
    (c.low_y + half_h) - (c.top_y - half_h)
}

/// A 类：全程有限 + 确定性。修复前后都必须成立。
#[test]
fn all_variants_stay_finite_and_deterministic() {
    for c in CASES {
        let a = run(&c);
        for (label, v) in [("low.y", a.low_y), ("top.y", a.top_y), ("|v|max", a.v_max)] {
            assert!(
                v.is_finite(),
                "{c:?} 的 {label} 必须有限，实测 {v} —— 求解器发散出 NaN/Inf 了？"
            );
        }
        let b = run(&c);
        assert_eq!(
            a.low_y.to_bits(),
            b.low_y.to_bits(),
            "{c:?} 的 low.y 两次运行必须逐位相同（确定性契约）"
        );
        assert_eq!(
            a.top_y.to_bits(),
            b.top_y.to_bits(),
            "{c:?} 的 top.y 两次运行必须逐位相同（确定性契约）"
        );
    }
}

/// 该用例是否属于「健康对照组」：无 yaw，且初始**无穿透**。
///
/// 「初始穿透」的变体（G）虽然也无 yaw，但它一开局就在穿透状态里，谈不上
/// 「收敛到静止堆叠」—— 它的发散由初始条件驱动，不参与这组对照。
fn is_resting_control(c: &Case) -> bool {
    !c.yaw && initial_overlap(c) <= 0.0
}

/// A 类：**无 yaw 的对照组必须收敛到几何上正确的静止堆叠位置并入睡**。
///
/// 这是「健康路径」的 characterization —— 它的作用是给 yaw 变体的发散提供**对照**：
/// 若连对照组都不收敛，那么「yaw 是开关」这个结论就没有立足点。
///
/// 静止位置的期望值由几何直接给出（不是抄来的实测值）：
/// - 下层盒落在地面上（地面顶面 y = 0）⇒ `low.y = half.y`；
/// - 下层盒顶面 = `2·half.y`；上层盒落在它上面 ⇒ `top.y = 3·half.y`。
#[test]
fn control_cases_without_yaw_converge_to_resting_stack() {
    // 对照组名单写死：用例表一改，这条就红 —— 防止「对照组」被悄悄换掉。
    let expected_controls = ["A", "C", "I"];
    let actual: Vec<&str> = CASES
        .iter()
        .filter(|c| is_resting_control(c))
        .map(|c| c.name.split(' ').next().unwrap_or("?"))
        .collect();
    assert_eq!(
        actual, expected_controls,
        "健康对照组名单变了：实际 {actual:?}，期望 {expected_controls:?}"
    );

    for c in CASES.iter().filter(|c| is_resting_control(c)) {
        let r = run(c);
        let expect_low = c.half.y;
        let expect_top = 3.0 * c.half.y;
        assert!(
            (r.low_y - expect_low).abs() < 0.01,
            "对照组 {c:?} 的 low.y 应静止在 {expect_low}（几何值），实测 {}",
            r.low_y
        );
        assert!(
            (r.top_y - expect_top).abs() < 0.01,
            "对照组 {c:?} 的 top.y 应静止在 {expect_top}（几何值），实测 {}",
            r.top_y
        );
        assert_eq!(r.low_sleep, Some(true), "对照组 {c:?} 的下层盒应收敛入睡");
        assert_eq!(r.top_sleep, Some(true), "对照组 {c:?} 的上层盒应收敛入睡");
    }
}

/// A 类（2026-12-25 批次 K 新增）：**带 yaw 的变体也必须收敛到几何静止位置并入睡**。
///
/// 这是 `KNOWN_GAPS` **#10** 的**反向闸门**：该缺口登记的现象是「带 yaw 的变体
/// 发散」（旧实测表：B 的 `top.y` = 22.88920、D = 446.65247、H = 2351.95605）。
/// **2026-12-25 实测**：那些发散**已不复现** ⇒ #10 按「前提被实测证伪」关闭。
/// ⇒ 本闸门把「不再发散」钉成**可执行契约**：将来谁把 yaw 的发散改回来，这条会红。
///
/// 期望值由**几何**给出（不是抄来的实测值）：
/// - 下层盒落在地面上（地面顶面 y = 0）⇒ `low.y = half.y`；
/// - 下层盒顶面 = `2·half.y`；上层盒落在它上面 ⇒ `top.y = 3·half.y`。
///
/// 名单写死：用例表一改，这条就红 —— 防止「被守护的变体」被悄悄换掉。
#[test]
fn yaw_variants_also_converge_to_resting_stack() {
    let expected_yaw_cases = ["B", "D", "F", "H"];
    let actual: Vec<&str> = CASES
        .iter()
        .filter(|c| c.yaw && initial_overlap(c) <= 0.0)
        .map(|c| c.name.split(' ').next().unwrap_or("?"))
        .collect();
    assert_eq!(
        actual, expected_yaw_cases,
        "被守护的 yaw 变体名单变了：实际 {actual:?}，期望 {expected_yaw_cases:?}"
    );

    for c in CASES.iter().filter(|c| c.yaw && initial_overlap(c) <= 0.0) {
        let r = run(c);
        let expect_low = c.half.y;
        let expect_top = 3.0 * c.half.y;
        assert!(
            (r.low_y - expect_low).abs() < 0.01,
            "yaw 变体 {c:?} 的 low.y 应静止在 {expect_low}（几何值），实测 {} —— \
             发散又回来了？",
            r.low_y
        );
        assert!(
            (r.top_y - expect_top).abs() < 0.01,
            "yaw 变体 {c:?} 的 top.y 应静止在 {expect_top}（几何值），实测 {} —— \
             发散又回来了？",
            r.top_y
        );
        assert_eq!(r.low_sleep, Some(true), "yaw 变体 {c:?} 的下层盒应收敛入睡");
        assert_eq!(r.top_sleep, Some(true), "yaw 变体 {c:?} 的上层盒应收敛入睡");
    }
}
/// A 类：**用例表必须保持「单变量对照」结构**。
///
/// 这是测具的自检 —— 如果有人改了某个用例的常量、对照关系就悄悄失效了，
/// 那么「yaw 是开关」的结论会变成一句没有依据的话。用例表一旦被改坏，这条会红。
#[test]
// 用例表里的常量是**字面量**，对照关系要求「同起始高度 / 同迭代数」严格相等 ——
// 这正是本测试要守护的东西（有人改了常量就必须红）。因此显式豁免 `float_cmp`。
#[allow(clippy::float_cmp)]
fn case_table_keeps_single_variable_contrasts() {
    let by_name = |n: &str| -> &Case {
        CASES
            .iter()
            .find(|c| c.name.starts_with(n))
            .unwrap_or_else(|| panic!("用例 {n} 不存在"))
    };

    // A↔B、C↔D、E↔G、H↔I：只差 yaw。
    for (x, y) in [("A", "B"), ("C", "D"), ("E", "G"), ("H", "I")] {
        let cx = by_name(x);
        let cy = by_name(y);
        assert_ne!(
            cx.yaw, cy.yaw,
            "{x}↔{y} 必须一个 yaw 一个不 yaw，否则不是单变量对照"
        );
        assert_eq!(cx.half, cy.half, "{x}↔{y} 必须同形状，否则不是单变量对照");
        assert_eq!(
            cx.low_y, cy.low_y,
            "{x}↔{y} 必须同起始高度，否则不是单变量对照"
        );
        assert_eq!(
            cx.top_y, cy.top_y,
            "{x}↔{y} 必须同起始高度，否则不是单变量对照"
        );
        assert_eq!(
            cx.iterations, cy.iterations,
            "{x}↔{y} 必须同迭代数，否则不是单变量对照"
        );
    }

    // D↔F：只差迭代数。
    let d = by_name("D");
    let f = by_name("F");
    assert_eq!(d.yaw, f.yaw, "D↔F 必须同 yaw");
    assert_eq!(d.half, f.half, "D↔F 必须同形状");
    assert_eq!(d.low_y, f.low_y, "D↔F 必须同起始高度");
    assert_eq!(d.top_y, f.top_y, "D↔F 必须同起始高度");
    assert_eq!(d.iterations, 12, "D 的迭代数基线被改了，对照关系需重新核对");
    assert_eq!(f.iterations, 64, "F 的迭代数基线被改了，对照关系需重新核对");

    // H / I：零间隙（恰好相切）—— 上下两盒既不重叠也不留缝。
    for n in ["H", "I"] {
        let c = by_name(n);
        assert!(
            initial_overlap(c).abs() < 1e-6,
            "{n} 必须是零间隙（初始重叠恰为 0），实测 {}",
            initial_overlap(c)
        );
    }
}

/// A 类：初始重叠 / 间隙的几何事实必须与用例名相符。
///
/// 旧表把 A / B 标成「有间隙」，但按几何算是**恰好相切**。这个断言把该事实钉死，
/// 防止文案再次跑偏。
#[test]
fn initial_geometry_matches_case_names() {
    for c in CASES {
        let overlap = initial_overlap(&c);
        match c.name {
            n if n.contains("有间隙") => assert!(
                overlap < -0.01,
                "用例 {c:?} 声称「有间隙」，但初始重叠为 {overlap}"
            ),
            n if n.contains("初始重叠0.4") => assert!(
                (overlap - 0.4).abs() < 1e-5,
                "用例 {c:?} 声称「初始重叠 0.4」，实测 {overlap}"
            ),
            n if n.contains("零间隙") => assert!(
                overlap.abs() < 1e-6,
                "用例 {c:?} 声称「零间隙」，实测 {overlap}"
            ),
            other => panic!("用例名 {other} 未声明初始几何关系"),
        }
    }
}

/// B 类：把缺陷指标打出来，**不断言**。修好之后这张表会变，那正是本文件存在的意义。
#[test]
fn rotated_body_instability_is_measured_not_asserted() {
    println!("\n=== 旋转体求解器发散：隔离变量实测（240 帧 @ 60Hz = 4 秒）===");
    println!(
        "{:<34} {:>11} {:>11} {:>12} {:>7} {:>7}  sleep",
        "变体", "low.y", "top.y", "|v|max", "流形峰", "行峰"
    );
    for c in CASES {
        let r = run(&c);
        println!(
            "{:<34} {:>11.5} {:>11.5} {:>12.4} {:>7} {:>7}  {:?}/{:?}",
            c.name,
            r.low_y,
            r.top_y,
            r.v_max,
            r.manifolds_peak,
            r.rows_peak,
            r.low_sleep,
            r.top_sleep
        );
    }
    println!(
        "注：A↔B、C↔D、H↔I 只差 yaw；E↔G 只差 yaw 但两者都因**初始重叠 0.4 m**而发散；\
         F 把迭代从 12 提到 64 反而数量级恶化。"
    );
}
