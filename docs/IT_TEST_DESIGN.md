# gvpe-it 集成测试设计书

> 适用版本: gvpe-it v0.1.0 / Physis v0.9 skeleton
> 维护: 架构师（Mavis 接手 agent per DEC-008）
> 最后更新: 2026-09-01

---

## 1. 目的

`gvpe-it` 是 Physis 物理引擎的**跨 crate 集成测试工程**。它和 `gvpe-mock` 互补:

- `gvpe-mock` 测 **C ABI 表面契约**（错误码矩阵 / 边界输入 / 5 入口行为）—— 外部视角。
- `gvpe-it` 测 **crate 间集成正确性**（数据流 / 类型转换 / 数值不变量）—— 内部视角。

具体目标:

1. **跨 crate 数据流一致性**: `gvpe-math` (Vec3/Quat/Transform) → `gvpe-core`
   (BodySpec/RuntimeDescriptor) → `gvpe-ffi` (GvpeTransform/C ABI 出口)。
   验证 3 crate 之间的类型转换 / 字段布局 / 数值精度无信息丢失。
2. **集成路径端到端**: 走真实公共 API（不走 `gvpe_ffi_runtime_create` + manual
   descriptor 注入），构造 `RuntimeDescriptor` → 透传 FFI → 读回数据,确认跨 crate
   边界无副作用 / 内存泄漏 / 类型错配。
3. **byte layout 一致性**: `GvpeTransform` (C ABI 侧) 与 `gvpe-ffi_body_get_transform`
   写入的字节序严格一致（C 端依赖此契约做 DllImport）。
4. **不变量**: body_count 守恒 / get_transform 返回值与初始 spec 数值一致 /
   `Quat::from_euler_ypr` 与 FFI 端 `rotation[4]` 字节序一致。

---

## 2. 范围

### 2.1 涉及的 crate

| crate | 角色 | 在 IT 中如何用 |
| ----- | ---- | -------------- |
| `gvpe-math` | 基础数学（Vec3 / Quat / Mat3 / Transform / Aabb） | 构造原始数值 |
| `gvpe-core` | 场景构建（BodySpec / RuntimeDescriptor / PhysicsProfile） | 装填 descriptor |
| `gvpe-ffi`  | C ABI 出口（GvpeRuntime / GvpeTransform / 5 extern "C"）| 读回 transform / 步进 |
| `gvpe-it`   | IT 工程自身（fixture / scenario / invariant helper）      | 提供 builder + 不变量断言 |

### 2.2 覆盖的集成路径

| 路径 | 用例 |
| ---- | ---- |
| `math::Vec3` → `core::InitialTransform.translation` | case_it_01 |
| `math::Quat` → `core::InitialTransform.rotation_yaw_pitch_roll` | case_it_01 |
| `core::RuntimeDescriptor` → `ffi::GvpeRuntime::with_descriptor` | case_it_02 ~ 06 |
| `ffi::GvpeTransform.translation` ← FFI 读回 | case_it_02, 05, 06 |
| `ffi::GvpeTransform.rotation` (x,y,z,w 序) ← FFI 读回 | case_it_05 |
| `ffi::body_count` 跨 crate 返回 `i32` | case_it_03, 04, 06, 09 |
| `ffi::step` 跨 crate 推进 (无物理 v0.9) | case_it_03, 04, 06, 09 |
| 错误码契约 (NullHandle / BodyOutOfBounds / Unknown) 跨 crate 一致 | case_it_03 |
| byte layout: `GvpeTransform` size/align/offset | case_it_05 |
| random fixture 跨调用确定性 (ChaCha8 seed) | case_it_08 |

### 2.3 不覆盖

- **C 端 native 调用**: 那是 `gvpe-unity` / `gvpe-unreal` / `gvpe-godot` binding crate 的活。
- **错误码矩阵**: 已由 `gvpe-mock` 覆盖,本工程只做"跨 crate 错误码透传"的最小验证。
- **物理推进正确性**: v0.9 skeleton `step` 只递增计数器,无 integrate。v0.10+ 集成
  `gvpe-dynamics` 后再补物理不变量（动量守恒 / 能量有界）。
- **并发 / 线程安全**: v0.9 skeleton 不内置锁,本工程不重复测。

---

## 3. 测试架构

### 3.1 crate 结构

```
crates/gvpe-it/
├── Cargo.toml                # workspace member,依赖 gvpe-math + gvpe-core + gvpe-ffi(mock)
├── src/
│   ├── lib.rs                # 公开 API 文档
│   ├── fixture.rs            # IntegrationFixture + SingleBodyGoldenValues + random_50()
│   ├── scenario.rs           # StepScenario (RAII 包装) + transforms_approx_eq
│   └── invariant.rs          # InvariantChecker (builder 模式) + InvariantFailure
├── tests/
│   └── cross_crate.rs        # 9 个集成测试用例 (case_it_01 ~ case_it_09)
└── scripts/
    └── run_it_tests.ps1      # PowerShell 跑测脚本
```

### 3.2 与 `gvpe-mock` 的角色分工

| 维度 | `gvpe-mock` | `gvpe-it` |
| ---- | ----------- | --------- |
| 测试对象 | C ABI 表面契约 | 内部 crate 集成 |
| 视角 | 外部（C 端集成方） | 内部（Rust 集成方） |
| 错误码覆盖 | 7 错误码全矩阵 (case_07 + case_13) | 跨 crate 透传最小验证 (case_it_03) |
| 数据流覆盖 | 不测,只测契约 | 测 math+core+ffi 数值一致性 |
| 用例来源 | `mock` feature 钩子 | 真实公共 API |
| 跑测脚本 | `run_mock_tests.ps1` | `run_it_tests.ps1` |

---

## 4. 用例设计

### 4.1 case_it_01: math → core 数据流

```
Vec3(2.5, -1.5, 4.0) → BodySpec::initial_transform.translation
Quat::from_euler_ypr(0.5, 0, 0) → BodySpec::initial_transform.rotation_yaw_pitch_roll
```

断言: `core 读回的 translation == math 原始值` (ε=1e-6) / `YPR 数组一致`。

### 4.2 case_it_02: core → ffi 数据流

```
RuntimeDescriptor → GvpeRuntime::with_descriptor
gvpe_ffi_body_get_transform(0) → GvpeTransform
比对金标准 SingleBodyGoldenValues.transform_ffi
```

### 4.3 case_it_03: ffi 错误码透传

```
step(1/60) → 0
body_count → 1
get_transform(99) → Err(4)  // BodyOutOfBounds
step(NaN) → 7  // Unknown
```

### 4.4 case_it_04: 50 body 随机 fixture 数值不变量

```
IntegrationFixture::random_50() → 50 body
50 次 step 全部成功
50 body translation/rotation 全部 finite
```

### 4.5 case_it_05: byte layout 一致性

```
assert_eq!(size_of::<GvpeTransform>(), 28)  // 3+4 f32, 4-byte align, no padding
assert_eq!(align_of::<GvpeTransform>(), 4)
assert_eq!(rotation 字段偏移, 12)
非零 YPR → get_transform 读回的 rotation[4] 字节序 == (x, y, z, w)
```

### 4.6 case_it_06: 端到端 round-trip

```
5 body descriptor → 10 次 step → 5 body get_transform 全部有限 + translation == 期望
body_count 守恒
```

### 4.7 case_it_07: golden values 自洽性

```
SingleBodyGoldenValues 内 5 元组互相一致(transform_ffi.translation == translation_math.x 等)
```

### 4.8 case_it_08: random fixture 跨调用确定性

```
random_50() 调用两次 → body[0] translation.x 一致 + YPR 一致
```

### 4.9 case_it_09: step 推进后 body_count 守恒

```
10 body → 1000 次 step → body_count 仍 = 10 (v0.9 skeleton step 不增删 body)
```

---

## 5. 跑测流程

### 5.1 命令行

```bash
cargo test -p gvpe-it
```

### 5.2 PowerShell 包装

```powershell
pwsh ./crates/gvpe-it/scripts/run_it_tests.ps1
pwsh ./crates/gvpe-it/scripts/run_it_tests.ps1 -NoBuild
pwsh ./crates/gvpe-it/scripts/run_it_tests.ps1 -AllFeatures
```

脚本行为同 `run_mock_tests.ps1`（`cmd.exe /c` 包装 + `--no-fail-fast` 在 `--` 前 + 退出码透传）。

### 5.3 退出码语义

- `0`: 全部 PASS。
- 非 0: 至少 1 个用例 FAIL/ERROR。详见 `build_gvpe_it.log`。

---

## 6. 已知缺口 (Known Gaps)

| 缺口项 | 后续动作 |
| ------ | -------- |
| 真正的物理推进 (integrate / project) | v0.10+ 集成 `gvpe-dynamics` 后,加物理不变量测试 (动量守恒 / 能量有界) |
| 跨 crate 错误码全矩阵回归 (7 码) | 已由 `gvpe-mock` 覆盖,本工程仅做最小透传验证 (case_it_03) |
| C 端 native 跨语言集成 | `gvpe-unity` / `gvpe-unreal` / `gvpe-godot` binding crate 范围 |
| 并发 / 线程安全 | v0.9 skeleton 不内置锁,留 v0.10+ |

---

## 7. CI 集成 (建议)

```yaml
# .github/workflows/it.yml (建议,与 mock 并列)
name: gvpe-it
on: [push, pull_request]
jobs:
  it:
    runs-on: windows-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - name: Run integration tests
        shell: pwsh
        run: ./crates/gvpe-it/scripts/run_it_tests.ps1
      - name: Upload log
        if: always()
        uses: actions/upload-artifact@v4
        with:
          name: gvpe-it-log
          path: build_gvpe_it.log
```

---

## 8. 修订历史

| 版本 | 日期       | 修订人                                      | 摘要                                              |
| ---- | ---------- | ------------------------------------------- | ------------------------------------------------- |
| v0.1 | 2026-09-01 | 架构师（Mavis 接手 agent per DEC-008）       | 初版: 跨 crate 数据流 / byte layout / 9 个集成用例 (case_it_01~09) + PowerShell 跑测脚本 + 设计书 |
