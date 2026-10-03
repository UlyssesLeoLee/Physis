# gvpe-mock 测试设计书

> 适用版本: gvpe-mock v0.1.0 / Physis v0.9 skeleton
> 维护: 架构师（Mavis 接手 agent per DEC-008）
> 最后更新: 2026-10-02
> 关联文档: [`IT_TEST_DESIGN.md`](./IT_TEST_DESIGN.md)（姊妹工程 `gvpe-it`，见 §9 联动维护规范）

---

## 1. 目的

`gvpe-mock` 是 Physis 物理引擎的**对外 mock 测试工程**。它独立于主仓 CI,
但和生产 crate 共享 workspace,目的是:

1. **覆盖 C ABI 全表面**: 验证 5 个 `extern "C"` 入口 (create / destroy /
   step / body_count / body_get_transform) 在 Rust 端的契约,作为 C 端
   (Unity DllImport / Unreal / Godot GDExtension) 集成的**前置单测**。
2. **错误码矩阵**: 验证 `FfiError::code()` 返回的 `i32` 与 C 端语义一致,
   防止 C 端按错误码分发逻辑时拿到意外值。
3. **边界输入**: null 句柄 / null 输出指针 / NaN dt / 负 dt / 越界 body_idx,
   每条都对应 C 端实际会遇到的 corner case。
4. **可复现性 (determinism)**: 提供两套 fixture —— 固定数据的 deterministic
   + 固定种子的 statistical —— 让 CI 跑测结果 byte-for-byte 稳定。

与 `gvpe-ffi::tests` 内嵌单测的差异:

| 维度              | `gvpe-ffi::tests`           | `gvpe-mock` (本工程)        |
| ----------------- | --------------------------- | --------------------------- |
| 形态              | crate 内 `mod tests`         | workspace 独立 member crate  |
| 跑测入口          | `cargo test -p gvpe-ffi`     | `cargo test -p gvpe-mock`    |
| PowerShell 包装   | 无                           | `scripts/run_mock_tests.ps1` |
| 测试设计书        | 无                           | 本文档                      |
| Fixture           | 单一 inline `make_test_body` | deterministic + statistical |
| 报告聚合          | `cargo test` 文本            | `TestReport` 结构体         |

---

## 2. 范围

### 2.1 覆盖的 C ABI 入口

| 入口                                 | 测试用例                          |
| ------------------------------------ | --------------------------------- |
| `gvpe_ffi_runtime_create`            | case_01, case_08 (smoke)          |
| `gvpe_ffi_runtime_destroy`           | case_01 (含 null no-op)           |
| `gvpe_ffi_step`                      | case_02, case_05, case_06, case_08 |
| `gvpe_ffi_body_count`                | case_03, case_05                  |
| `gvpe_ffi_body_get_transform`        | case_04, case_06, case_07, case_08 |

### 2.2 覆盖的错误码

| 变体                          | code | 触发路径                                       | 覆盖用例          |
| ----------------------------- | ---- | ---------------------------------------------- | ----------------- |
| (success)                     | 0    | create 返 non-null / step 正常 dt              | case_01, case_02, case_13 |
| `NullHandle`                  | 1    | step(null) / get_transform(null) / null out    | case_02, case_04, case_07, case_13 |
| `DanglingHandle`              | 2    | `gvpe_ffi_mock_mark_destroyed` 注入             | case_09, case_13  |
| `EmptyRuntime`                | 3    | `gvpe_ffi_mock_strict_empty_once` 注入         | case_10, case_13  |
| `BodyOutOfBounds`             | 4    | idx >= body_count / idx = u32::MAX             | case_04, case_07, case_08, case_13 |
| `Core`                        | 5    | `gvpe_ffi_mock_inject_core_error` 注入         | case_11, case_13  |
| `Panic`                       | 6    | `gvpe_ffi_mock_panic_on_next` 注入 → catch_unwind | case_12, case_13  |
| `Unknown`                     | 7    | NaN dt / 负 dt                                  | case_02, case_07, case_13 |

**7 错误码全部覆盖,完整 0~7 矩阵回归见 case_13。**

### 2.3 覆盖的边界

- **null 句柄**: step / body_count / body_get_transform 三入口全覆盖。
- **null 输出指针**: body_get_transform。
- **NaN dt**: step。
- **负 dt**: step。
- **零 dt**: step (允许, v0.9 skeleton 不区分 0 与正)。
- **越界 body_idx**: =body_count / u32::MAX。
- **double-free 防御**: MockRuntime RAII + 显式 destroy 二次 no-op。
- **空 runtime**: body_count = 0 / get_transform(0) 越界。

### 2.4 不覆盖

- C 端 native 编译产物 (`*.a` / `*.dll` / `*.so`) 的 ABI 兼容性 ——
  那是 `gvpe-unity` / `gvpe-unreal` / `gvpe-godot` binding crate 的活。
- 真正的物理推进 (integrate / project / 碰撞) —— `gvpe-ffi` 的 `step` 在 v0.9 只递增
  计数器,本工程不测物理量。**物理量断言由姊妹工程 `gvpe-it` 承担**
  （`IT_TEST_DESIGN.md` §4.10,覆盖 `gvpe-dynamics` 自由落体 / `gvpe-collision` 球对 /
  `gvpe-solver` 堆叠收敛),本工程不重复测。
- 性能基准 —— 那是 `criterion` bench 的活,本工程不抢。
- 内存安全 sanitizer (ASan / MSan / TSan) —— CI 层做,本工程不重复。

---

## 3. Fixture 设计

### 3.1 Deterministic fixture

`DeterministicFixture` (`crates/gvpe-mock/src/fixture.rs`) 是**完全无随机**的
固定数据:

- 5 个 body 排成一列 (X 轴 1m 间距) + 1 个 Y 轴 1m 高、半径 0.25、YPR 旋转 45° 的 body。
- `body_count()` = 5 (const)。
- `typical_dt()` = 1/60 (60 FPS)。
- `step_loops()` = 1024 (压力测试次数)。

**复现性保证**: 整份 fixture 是 `const`-可构造,跨 OS / 跨 rustc / 跨
`rand` 版本 byte-for-byte 复现。

### 3.2 Statistical fixture

`StatisticalFixture` 是**固定种子 + 可复现随机**:

- 种子: `0xDEAD_BEEF_CAFE_F00D` (高对比度常量,排查时一眼可识别)。
- RNG: `rand_chacha::ChaCha8Rng` —— 周期充足 / 平台无关。
- body 数: 测试参数 (默认 100)。
- 位置范围: ±100 m。
- 半径范围: 0.1 ~ 1.0 m。
- dt 范围: 1/240 ~ 1/30 s。

**断言不变量 (不断言具体值)**:

- 所有 body translation / rotation 始终 finite (无 NaN/Inf 泄漏)。
- step 256 次全部返 0。
- body_count 在 step 循环后不变。

**为什么不断言具体值**: Physis 是确定性物理引擎,但 v0.9 skeleton 的
`gvpe_ffi_step` 还没接 `gvpe-dynamics`;一旦集成,具体数值会跟着物理
实现走。Statistical fixture 只验证"骨架不变量",避免后续集成时大改
测试期望值。

---

## 4. 用例设计

### 4.1 case_01: create / destroy happy path + null destroy

```
gvpe_ffi_runtime_create() → 句柄非 null
gvpe_ffi_runtime_destroy(handle)
gvpe_ffi_runtime_destroy(null) → 不 panic
```

### 4.2 case_02: step happy + 错误码

```
step(empty_runtime, 1/60) → 0
step(handle, NaN) → 7 (Unknown)
step(handle, -0.01) → 7 (Unknown)
step(handle, 0.0) → 0 (允许)
```

### 4.3 case_03: body_count happy + null

```
runtime_with_bodies(DeterministicFixture::bodies())
body_count() → 5
body_count(null) → 1 (NullHandle)
```

### 4.4 case_04: body_get_transform happy + 越界 + null

```
get_transform(runtime, 0, &out) → 0, out.translation == [0,0,0]
get_transform(runtime, 5, &out) → 4 (BodyOutOfBounds)
get_transform(runtime, u32::MAX, &out) → 4
get_transform(runtime, 0, null) → 1 (NullHandle)
get_transform(null, 0, &out) → 1
```

### 4.5 case_05: deterministic 1024 步循环

```
runtime_with_bodies(DeterministicFixture::bodies())
for i in 0..1024: step(typical_dt) → 全部 0
body_count() 仍 == 5
```

### 4.6 case_06: statistical 100 body / 256 步

```
StatisticalFixture::with_seed(100)
fill(descriptor) → 100 body
get_transform(0..99) 全部 0 且 translation/rotation finite
dt_sequence(256)
for dt in dts: step(dt) → 全部 0
step(extra) → 0
```

### 4.7 case_07: 错误码矩阵完整性 (基础版)

显式重放 0/1/4/7 4 个基础错误码路径,记录 DanglingHandle(2) / EmptyRuntime(3) /
Core(5) / Panic(6) 4 个变体在 v0.9 skeleton 下的**覆盖率缺口**,留给 v0.10+ 集成 `gvpe-dynamics` 后补。

### 4.8 case_08: 端到端 smoke

模拟 C 端真实调用形态: create → step×3 → body_count(空) → get_transform (空越界) → destroy。

### 4.9 case_09: DanglingHandle(2)

```
gvpe_ffi_mock_mark_destroyed(handle)
step(handle, ...) → 2
body_count(handle) → 2
body_get_transform(handle, 0, &out) → 2
gvpe_ffi_runtime_destroy(handle)  // 真 free
```

### 4.10 case_10: EmptyRuntime(3) 严格模式

```
step(handle, 1/60) → 0  // 空 runtime 默认允许
gvpe_ffi_mock_strict_empty_once(handle)
step(handle, 1/60) → 3  // 严格模式触发
step(handle, 1/60) → 0  // 一次性消费,恢复
```

### 4.11 case_11: Core(5) 透传

```
gvpe_ffi_mock_inject_core_error(handle, 999)
step(handle, 1/60) → 5
gvpe_ffi_mock_inject_core_error(handle, 999)
body_count(handle) → 5
step(handle, 1/60) → 0  // 一次性消费
```

### 4.12 case_12: Panic(6) 捕获

```
gvpe_ffi_mock_panic_on_next(handle)
step(handle, 1/60) → 6  // panic 被 catch_unwind 转成 6
step(handle, 1/60) → 0  // 一次性消费
gvpe_ffi_mock_panic_on_next(handle)
body_count(handle) → 6
```

### 4.13 case_13: 完整 0~7 错误码矩阵回归

7 个错误码 (0~7) 一次性跑完,任一失败即整个 case fail。**回归保护**: 后续若改 FFI 入口
逻辑改动 7 码的触发路径,此 case 立刻报红。

---

## 5. 跑测流程

### 5.1 命令行

```bash
cargo test -p gvpe-mock
```

### 5.2 PowerShell 包装

```powershell
pwsh ./crates/gvpe-mock/scripts/run_mock_tests.ps1
pwsh ./crates/gvpe-mock/scripts/run_mock_tests.ps1 -NoBuild
pwsh ./crates/gvpe-mock/scripts/run_mock_tests.ps1 -AllFeatures
```

脚本行为:

1. `cargo build -p gvpe-mock --tests` (默认; `-NoBuild` 跳过)。
2. `cargo test -p gvpe-mock --no-fail-fast --test ffi_surface --test error_code_matrix -- --test-threads=1`。
3. 合并 stdout/stderr → `build_gvpe_mock.log`。
4. 解析 `test result:` 摘要行打印到控制台。
5. `exit $LASTEXITCODE` —— CI 可直接据此判定。

**注意**: 脚本跑两个集成测试文件:
- `--test ffi_surface` (case_01~08, 8 用例)
- `--test error_code_matrix` (case_09~13, 5 用例)
共 13 个集成用例 + 11 个 lib 内 unit test 走 `cargo test -p gvpe-mock`(不带 `--test` 过滤) 时一并跑,CI 建议加这步作为前置 gate。

### 5.3 退出码语义

- `0`: 全部 PASS。
- 非 0: 至少 1 个用例 FAIL/ERROR。详见 `build_gvpe_mock.log`。

---

## 6. v0.9 错误码可达性推导 + mock 钩子补缺

### 6.1 v0.9 skeleton 结构可达性分析

v0.9 skeleton 在不引入 mock 钩子的情况下,4 个错误码变体**结构上不可达**:

| 错误码 | 不可达原因 (v0.9) |
| ------ | ------------------ |
| `DanglingHandle(2)` | `RuntimeInner` 无 `generation` 字段,destroy 后句柄立即 `Box::from_raw` 释放,二次 use 是 UB 而非错误码 |
| `EmptyRuntime(3)`   | `step` / `body_count` / `body_get_transform` 全部不区分空 runtime,生产语义允许"空场景" |
| `Core(5)`           | `FfiError::Core(gvpe_core::CoreError)` 仅在 v0.9 死代码 (`#[from] CoreError`) 路径上构造,实际无 FFI 入口透传 |
| `Panic(6)`          | `catch_unwind` 防御层在位,但 v0.9 路径上无任何 `panic!()` 调用,无触发器 |

### 6.2 mock 钩子设计

通过 `gvpe-ffi` 的 `mock` feature 暴露 4 个一次性注入钩子(均 `#[doc(hidden)]`,生产构建不可见):

| 钩子函数 | 作用 | 用例 |
| -------- | ---- | ---- |
| `gvpe_ffi_mock_mark_destroyed(handle)` | 把句柄标记为"已销毁",下次 FFI 入口返 `DanglingHandle(2)` | case_09 |
| `gvpe_ffi_mock_strict_empty_once(handle)` | 下次 `step` 在空 runtime 上返 `EmptyRuntime(3)`(一次性) | case_10 |
| `gvpe_ffi_mock_inject_core_error(handle, _code)` | 下次任意 FFI 入口返 `Core(5)`(一次性,i32 仅为占位) | case_11 |
| `gvpe_ffi_mock_panic_on_next(handle)` | 下次 FFI 入口 `panic!()`,由 `catch_unwind` 兜成 `Panic(6)`(一次性) | case_12 |

### 6.3 mock 钩子实现要点

- 所有钩子写入 `RuntimeInner` 的 4 个 `#[cfg(feature = "mock")]` 字段(`mock_mark_destroyed` /
  `mock_inject_core_error` / `mock_panic_on_next` / `mock_strict_empty_once`)。
- 内部辅助函数 `check_mock_flags(inner)` 在 3 个 FFI 入口 (`step` / `body_count` / `body_get_transform`)
  NullHandle 检查之后调用,优先返 DanglingHandle(2) / Core(5) / Panic(6)。
- `Panic` 触发**必须在 `catch_unwind` 闭包内部** `panic!()`,否则外层 `catch_unwind` 兜不住。
- `EmptyRuntime` 严格模式仅在 `step` 入口生效(`body_count` / `body_get_transform` 不区分空 runtime 是
  v0.9 的合理设计,生产端保留)。

### 6.4 已知缺口 (已大幅缩小)

| 缺口项 | 状态 | 说明 |
| ------ | ---- | ---- |
| 4 个错误码外部触发 | ✅ 已补 (case_09~12 + case_13 矩阵回归) | mock feature 钩子 |
| `add_body` FFI 入口 | ⏳ v0.10+ 集成 `gvpe-dynamics` 后加 | 同时删除 `with_descriptor` / `mock_*` 测试钩子 |
| 真正的物理推进 (integrate) | ✅ 已由姊妹工程覆盖（2026-10-02） | `gvpe-it` 第 2 阶段绕开 FFI 直测 `gvpe-dynamics` / `gvpe-collision` / `gvpe-solver`,见 `IT_TEST_DESIGN.md` §4.10;FFI 路径的物理读回待 `RuntimeInner` 接入后回接 |
| `DanglingHandle` 真 generation 校验 | ⏳ v0.10+ 集成 `Slab` 后 | 真 generation 字段替代 mock 标志 |

---

## 7. CI 集成

已落地 —— `.github/workflows/ci.yml` 的 `it-tests` job(2026-10-02,替代本节早前的
"建议"草案)。该 job 把 `gvpe-mock` 与姊妹工程 `gvpe-it` 放在**同一个 job** 里跑,
共用一次 checkout / 工具链 / cargo 缓存。

```yaml
# .github/workflows/ci.yml（实际内容节选）
it-tests:
  name: Integration Tests (gvpe-it + gvpe-mock)
  runs-on: ubuntu-latest
  steps:
    - uses: actions/checkout@v4
    - name: Install Rust toolchain
      uses: dtolnay/rust-toolchain@stable
    - name: Cache cargo registry
      uses: Swatinem/rust-cache@v2
    - name: Cross-crate integration tests
      run: cargo test -p gvpe-it -p gvpe-mock --all-features
```

要点:

- `gvpe-mock` 以 `features = ["mock"]` 依赖 `gvpe-ffi`(见 `crates/gvpe-mock/Cargo.toml`),
  故 4 个 mock 注入钩子在该命令下自动生效,**无需**额外 `--features gvpe-ffi/mock`。
- 该 job 无 `if:` 门控,每次 push / PR 到 `main` 或 `dev` 都跑(集成分支名为 `dev`)。

---

## 8. 修订历史

| 版本 | 日期       | 修订人                                      | 审批                                   | 摘要                                              |
| ---- | ---------- | ------------------------------------------- | -------------------------------------- | ------------------------------------------------- |
| v0.1 | 2026-08-31 | Ulysses                                     | 架构师（Mavis 接手 agent per DEC-008） | 初版: 5 入口 + 错误码矩阵 + deterministic + statistical fixture |
| v0.2 | 2026-08-31 | Ulysses                                     | 架构师（Mavis 接手 agent per DEC-008） | 补缺口: `gvpe-ffi` mock feature 加 4 个错误码注入钩子 (mark_destroyed / strict_empty_once / inject_core_error / panic_on_next),mock crate 加 case_09~13,7 错误码全矩阵回归 |
| v0.3 | 2026-10-02 | Ulysses                                     | 架构师（Mavis 接手 agent per DEC-008） | §7 CI 段由"建议"改为已落地的 `it-tests` job(与 `gvpe-it` 合并为一个 job);新增 §9 IT↔MOCK 联动维护规范 (T6) |

---

## 9. IT ↔ MOCK 文档联动维护规范（T6）

本文档与 [`IT_TEST_DESIGN.md`](./IT_TEST_DESIGN.md) 是姊妹工程，**互补不重叠**。
完整规范（边界定义 / 触发场景表 / 一致性检查）写在 `IT_TEST_DESIGN.md` §3.3，
本节只列 `gvpe-mock` 侧的义务，避免两份文档各维护一份会漂移的副本。

### 9.1 本工程负责什么

| 判据 | 归属 |
|------|------|
| 断言对象是 `extern "C"` 入口的**返回值 / 错误码** | → **本工程** |
| 断言对象是 `mock` feature **注入钩子**的可达性 | → **本工程** |
| 断言对象是 C 端集成方能观察到的**契约**（null / 越界 / 边界 dt） | → **本工程** |

### 9.2 本工程**不**负责什么（交给 `gvpe-it`）

| 判据 | 归属 |
|------|------|
| 跨 crate 的**数值一致性**（`Vec3` ↔ `GvpeTransform` ↔ `BodySpec`) | → `IT_TEST_DESIGN.md` §4.1 ~ 4.9 |
| **byte layout**（`GvpeTransform` size / align / 字段偏移) | → `IT_TEST_DESIGN.md` §4.5 |
| **物理量**（`gvpe-dynamics` 自由落体 / `gvpe-collision` 球对 / `gvpe-solver` 堆叠收敛） | → `IT_TEST_DESIGN.md` §4.10 |
| 7 错误码的**跨 crate 透传**最小验证 | → `IT_TEST_DESIGN.md` §4.3（case_it_03） |

> 7 错误码的**全矩阵**回归在**本工程**（case_13）;`gvpe-it` 只做最小透传,
> 不重复矩阵。两侧分工不重叠。

### 9.3 改动本工程时的同步义务

1. 改了 `extern "C"` 入口 / 错误码 / mock 钩子 → 改本工程 §2.1 / §2.2 / §6.2,
   并检查 `IT_TEST_DESIGN.md` §6「已知缺口」里是否有依赖该行为的条目需同步状态;
2. 改了跑测脚本参数 → 只改本工程 §5.2（`run_mock_tests.ps1` 与 `run_it_tests.ps1`
   互不引用，各自维护）;
3. 改了 CI job → 改本工程 §7 与 `IT_TEST_DESIGN.md` §7 **两处**（同一个 workflow 文件的
   同一个 job，不允许两边各写一份会漂移的副本）;
4. 用例编号**各自独立**（本工程 `case_NN`，`gvpe-it` `case_it_NN`），不互相编号。
