# GVPE 5D 追踪矩阵

> 本文件由 `gvpe-trace` 工具生成（`cargo run -p gvpe-trace -- report`）。
> **不要手工编辑** —— 手改会在下一次生成时被覆盖，且覆盖后无痕迹。

## 1. 概览

| 指标 | 数值 |
|---|---|
| 现行设计文档（份） | 67 |
| 现行文档编号（去重） | 67 |
| 归档设计文档（份） | 13 |
| 代码侧引用（处） | 121 |
| 文档侧引用（处） | 984 |
| error / warning | 0 / 33 |

## 2. 规则命中统计

| 规则 | 名称 | 级别 | 命中 | 说明 |
|---|---|---|---|---|
| T1 | `dangling-doc-id` | error | 0 | 代码引用了现行世代不存在的设计文档编号 |
| T2 | `duplicate-doc-id` | error | 0 | 现行世代同一文档编号对应多个文件，引用无法唯一定位 |
| T3 | `broken-anchor-link` | error | 0 | 链接目标不存在，或目标文档编号与引用编号不符 |
| T4 | `missing-section` | error | 0 | 引用的章节锚点在目标文档中没有对应标题 |
| T5 | `archive-id-leak` | error | 0 | 编号只在归档世代存在，现行代码指向了已归档文档 |
| T6 | `orphan-doc` | warning | 20 | 设计类文档从未被任何实现代码引用 |
| T7 | `id-case-inconsistency` | warning | 0 | 同一文档编号出现了大小写不一致的写法 |
| T8 | `archive-id-collision` | warning | 13 | 同一编号在现行世代与归档世代同时存在，按编号查找会命中错误目标 |
| T9 | `broken-doc-path` | error | 0 | 反引号里写的文档路径在仓库中不存在 |
| T10 | `broken-markdown-link` | error | 0 | Markdown 相对链接的目标文件不存在（点过去是 404） |

## 3. 发现明细

### T6 `orphan-doc`

- **设计文档 docs/00_foundation/00_vision.md（GVPE-DOC-00）从未被任何实现代码引用**
  - `docs/00_foundation/00_vision.md`
- **设计文档 docs/00_foundation/01_requirements.md（GVPE-DOC-01）从未被任何实现代码引用**
  - `docs/00_foundation/01_requirements.md`
- **设计文档 docs/02_modules/11_vector_design.md（GVPE-DOC-11）从未被任何实现代码引用**
  - `docs/02_modules/11_vector_design.md`
- **设计文档 docs/02_modules/12_energy_wave_field_design.md（GVPE-DOC-12）从未被任何实现代码引用**
  - `docs/02_modules/12_energy_wave_field_design.md`
- **设计文档 docs/02_modules/19_softbody_xpbd_design.md（GVPE-DOC-19）从未被任何实现代码引用**
  - `docs/02_modules/19_softbody_xpbd_design.md`
- **设计文档 docs/02_modules/22_vector_detailed_design.md（GVPE-DOC-22）从未被任何实现代码引用**
  - `docs/02_modules/22_vector_detailed_design.md`
- **设计文档 docs/02_modules/23_energy_wave_field_process_algorithms.md（GVPE-DOC-23）从未被任何实现代码引用**
  - `docs/02_modules/23_energy_wave_field_process_algorithms.md`
- **设计文档 docs/02_modules/24_fluid_fem_reservation_design.md（GVPE-DOC-24）从未被任何实现代码引用**
  - `docs/02_modules/24_fluid_fem_reservation_design.md`
- **设计文档 docs/02_modules/63_v0.8_api_surface.md（GVPE-DOC-63）从未被任何实现代码引用**
  - `docs/02_modules/63_v0.8_api_surface.md`
- **设计文档 docs/03_cross_cutting/14_performance_budget.md（GVPE-DOC-14）从未被任何实现代码引用**
  - `docs/03_cross_cutting/14_performance_budget.md`
- **设计文档 docs/03_cross_cutting/15_testing_strategy.md（GVPE-DOC-15）从未被任何实现代码引用**
  - `docs/03_cross_cutting/15_testing_strategy.md`
- **设计文档 docs/03_cross_cutting/27_qa_register.md（GVPE-DOC-27）从未被任何实现代码引用**
  - `docs/03_cross_cutting/27_qa_register.md`
- **设计文档 docs/04_detailed_design/21_graph_compiler_detailed_design.md（GVPE-DOC-21）从未被任何实现代码引用**
  - `docs/04_detailed_design/21_graph_compiler_detailed_design.md`
- **设计文档 docs/04_detailed_design/25_gpu_backend_detailed_design.md（GVPE-DOC-25）从未被任何实现代码引用**
  - `docs/04_detailed_design/25_gpu_backend_detailed_design.md`
- **设计文档 docs/04_detailed_design/56_logging_design.md（GVPE-DOC-56）从未被任何实现代码引用**
  - `docs/04_detailed_design/56_logging_design.md`
- **设计文档 docs/04_detailed_design/57_coding_standards.md（GVPE-DOC-57）从未被任何实现代码引用**
  - `docs/04_detailed_design/57_coding_standards.md`
- **设计文档 docs/04_detailed_design/59_algorithm_pseudocode_atlas.md（GVPE-DOC-59）从未被任何实现代码引用**
  - `docs/04_detailed_design/59_algorithm_pseudocode_atlas.md`
- **设计文档 docs/04_detailed_design/60_module_dependency_matrix.md（GVPE-DOC-60）从未被任何实现代码引用**
  - `docs/04_detailed_design/60_module_dependency_matrix.md`
- **设计文档 docs/04_detailed_design/61_performance_engineering.md（GVPE-DOC-61）从未被任何实现代码引用**
  - `docs/04_detailed_design/61_performance_engineering.md`
- **设计文档 docs/04_detailed_design/62_unsafe_inventory.md（GVPE-DOC-62）从未被任何实现代码引用**
  - `docs/04_detailed_design/62_unsafe_inventory.md`

### T8 `archive-id-collision`

- **GVPE-DOC-01 跨世代撞号：现行 docs/00_foundation/01_requirements.md ↔ 归档 docs/archive/01_PRE_Requirements.md**
  - `docs/00_foundation/01_requirements.md`
  - `docs/archive/01_PRE_Requirements.md`
- **GVPE-DOC-02 跨世代撞号：现行 docs/00_foundation/02_physics_ontology.md ↔ 归档 docs/archive/02_PRE_Basic_Design.md**
  - `docs/00_foundation/02_physics_ontology.md`
  - `docs/archive/02_PRE_Basic_Design.md`
- **GVPE-DOC-03 跨世代撞号：现行 docs/01_architecture/03_graph_schema.md ↔ 归档 docs/archive/03_PRE_Architecture_ADR.md**
  - `docs/01_architecture/03_graph_schema.md`
  - `docs/archive/03_PRE_Architecture_ADR.md`
- **GVPE-DOC-04 跨世代撞号：现行 docs/01_architecture/04_architecture.md ↔ 归档 docs/archive/04_PRE_Traceability_Matrix.md**
  - `docs/01_architecture/04_architecture.md`
  - `docs/archive/04_PRE_Traceability_Matrix.md`
- **GVPE-DOC-05 跨世代撞号：现行 docs/01_architecture/05_runtime_design.md ↔ 归档 docs/archive/05_PRE_Risk_Issue_Register.md**
  - `docs/01_architecture/05_runtime_design.md`
  - `docs/archive/05_PRE_Risk_Issue_Register.md`
- **GVPE-DOC-06 跨世代撞号：现行 docs/02_modules/06_collision_design.md ↔ 归档 docs/archive/06_PRE_MVP_Experiment_Plan.md**
  - `docs/02_modules/06_collision_design.md`
  - `docs/archive/06_PRE_MVP_Experiment_Plan.md`
- **GVPE-DOC-07 跨世代撞号：现行 docs/02_modules/07_solver_design.md ↔ 归档 docs/archive/07_PRE_Glossary.md**
  - `docs/02_modules/07_solver_design.md`
  - `docs/archive/07_PRE_Glossary.md`
- **GVPE-DOC-08 跨世代撞号：现行 docs/01_architecture/08_memory_design.md ↔ 归档 docs/archive/08_PRE_Detailed_Design.md**
  - `docs/01_architecture/08_memory_design.md`
  - `docs/archive/08_PRE_Detailed_Design.md`
- **GVPE-DOC-09 跨世代撞号：现行 docs/01_architecture/09_parallel_design.md ↔ 归档 docs/archive/09_PRE_Test_Case_List.md**
  - `docs/01_architecture/09_parallel_design.md`
  - `docs/archive/09_PRE_Test_Case_List.md`
- **GVPE-DOC-10 跨世代撞号：现行 docs/02_modules/10_ffi_design.md ↔ 归档 docs/archive/10_PRE_Testkit_Requirements.md**
  - `docs/02_modules/10_ffi_design.md`
  - `docs/archive/10_PRE_Testkit_Requirements.md`
- **GVPE-DOC-11 跨世代撞号：现行 docs/02_modules/11_vector_design.md ↔ 归档 docs/archive/11_PRE_Testkit_Basic_Design.md**
  - `docs/02_modules/11_vector_design.md`
  - `docs/archive/11_PRE_Testkit_Basic_Design.md`
- **GVPE-DOC-12 跨世代撞号：现行 docs/02_modules/12_energy_wave_field_design.md ↔ 归档 docs/archive/12_PRE_Testkit_Detailed_Design.md**
  - `docs/02_modules/12_energy_wave_field_design.md`
  - `docs/archive/12_PRE_Testkit_Detailed_Design.md`
- **GVPE-DOC-14 跨世代撞号：现行 docs/03_cross_cutting/14_performance_budget.md ↔ 归档 docs/archive/14_PRE_Diagrams.md**
  - `docs/03_cross_cutting/14_performance_budget.md`
  - `docs/archive/14_PRE_Diagrams.md`

## 4. 正向矩阵：设计文档 → 引用方

| 编号 | 文档 | 标题 | 代码引用 | 文档引用 | 状态 |
|---|---|---|---|---|---|
| GVPE-DOC-00 | `docs/00_foundation/00_vision.md` | GVPE — Vision（要件定義書） | 0 | 40 | 仅文档互引 |
| GVPE-DOC-01 | `docs/00_foundation/01_requirements.md` | GVPE — Requirements（要件定義書） | 0 | 49 | 仅文档互引 |
| GVPE-DOC-02 | `docs/00_foundation/02_physics_ontology.md` | GVPE — Physics Ontology（要件定義書） | 6 | 44 | 已连通 |
| GVPE-DOC-03 | `docs/01_architecture/03_graph_schema.md` | GVPE — Graph Schema（基本設計書） | 20 | 33 | 已连通 |
| GVPE-DOC-04 | `docs/01_architecture/04_architecture.md` | GVPE — Architecture（基本設計書） | 3 | 56 | 已连通 |
| GVPE-DOC-05 | `docs/01_architecture/05_runtime_design.md` | GVPE — Runtime Design（基本設計書） | 1 | 45 | 已连通 |
| GVPE-DOC-06 | `docs/02_modules/06_collision_design.md` | GVPE — Collision Design（基本設計書） | 10 | 21 | 已连通 |
| GVPE-DOC-07 | `docs/02_modules/07_solver_design.md` | GVPE — Solver Design（基本設計書） | 16 | 33 | 已连通 |
| GVPE-DOC-08 | `docs/01_architecture/08_memory_design.md` | GVPE — Memory Design（基本設計書） | 5 | 29 | 已连通 |
| GVPE-DOC-09 | `docs/01_architecture/09_parallel_design.md` | GVPE — Parallel Design（基本設計書） | 11 | 38 | 已连通 |
| GVPE-DOC-10 | `docs/02_modules/10_ffi_design.md` | GVPE — FFI 设计（C ABI 設計）（基本設計書） | 6 | 34 | 已连通 |
| GVPE-DOC-11 | `docs/02_modules/11_vector_design.md` | GVPE — 向量空间设计（ベクトル空間設計）（基本設計書） | 0 | 21 | 仅文档互引 |
| GVPE-DOC-12 | `docs/02_modules/12_energy_wave_field_design.md` | GVPE — 能量 / 波 / 场 / 过程 扩展设计（基本設計書） | 0 | 11 | 仅文档互引 |
| GVPE-DOC-13 | `docs/05_future/13_3dgs_future_design.md` | GVPE — 3DGS 物理反演未来设计（基本設計書） | 0 | 22 | 仅文档互引 |
| GVPE-DOC-14 | `docs/03_cross_cutting/14_performance_budget.md` | GVPE — 性能预算（性能予算）（基本設計書） | 0 | 43 | 仅文档互引 |
| GVPE-DOC-15 | `docs/03_cross_cutting/15_testing_strategy.md` | GVPE — 测试策略（テスト戦略）（基本設計書） | 0 | 38 | 仅文档互引 |
| GVPE-DOC-16 | `docs/03_cross_cutting/16_dependency_license.md` | GVPE — 依赖与许可证审查（依存関係・ライセンス審査）（基本設計書） | 1 | 43 | 已连通 |
| GVPE-DOC-17 | `docs/04_detailed_design/17_detailed_design.md` | GVPE — Detailed Design（詳細設計書） | 14 | 73 | 已连通 |
| GVPE-DOC-18 | `docs/02_modules/18_joints_ccd_design.md` | GVPE — Joints & CCD Detailed Design（ジョイント・CCD 詳細設計書） | 14 | 16 | 已连通 |
| GVPE-DOC-19 | `docs/02_modules/19_softbody_xpbd_design.md` | GVPE — XPBD / Rope / Cloth / SoftBody / Particle Detailed Design（詳細設計書） | 0 | 10 | 仅文档互引 |
| GVPE-DOC-20 | `docs/02_modules/20_shape_advanced_design.md` | GVPE — Advanced Shapes & GJK/EPA Detailed Design（詳細設計書） | 2 | 3 | 已连通 |
| GVPE-DOC-21 | `docs/04_detailed_design/21_graph_compiler_detailed_design.md` | GVPE — Graph Store & Compiler Detailed Design（詳細設計書） | 0 | 15 | 仅文档互引 |
| GVPE-DOC-22 | `docs/02_modules/22_vector_detailed_design.md` | GVPE — Vector Space Detailed Design（詳細設計書） | 0 | 9 | 仅文档互引 |
| GVPE-DOC-23 | `docs/02_modules/23_energy_wave_field_process_algorithms.md` | GVPE — Energy / Wave / Field / Process Runtime Algorithms（詳細設計書） | 0 | 7 | 仅文档互引 |
| GVPE-DOC-24 | `docs/02_modules/24_fluid_fem_reservation_design.md` | GVPE — Fluid & FEM Interface Reservation（詳細設計書） | 0 | 7 | 仅文档互引 |
| GVPE-DOC-25 | `docs/04_detailed_design/25_gpu_backend_detailed_design.md` | GVPE — GPU Compute Backend Detailed Design（詳細設計書） | 0 | 11 | 仅文档互引 |
| GVPE-DOC-26 | `docs/03_cross_cutting/26_tech_selection.md` | GVPE — 技术选型（基本設計書） | 3 | 132 | 已连通 |
| GVPE-DOC-27 | `docs/03_cross_cutting/27_qa_register.md` | GVPE — 实施前 QA 登记表（基本設計書） | 0 | 39 | 仅文档互引 |
| GVPE-DOC-28 | `docs/06_process/28_workflow.md` | GVPE — 工程工作流基线（基本設計書） | 0 | 8 | 仅文档互引 |
| GVPE-DOC-29 | `docs/06_process/29_unit_test_spec_template.md` | 单元测试规格书模板（Unit Test Spec Template） | 0 | 2 | 仅文档互引 |
| GVPE-DOC-30 | `docs/06_process/30_integration_test_spec_template.md` | 集成测试规格书模板（Integration Test Spec Template） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-31 | `docs/06_process/31_pilot_integration_agreement.md` | 集成方 Pilot 协议模板（Integration Partner Pilot Agreement） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-32 | `docs/06_process/32_system_test_spec_template.md` | 系统测试规格书模板（System Test Spec Template） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-33 | `docs/06_process/33_typical_game_scenarios.md` | 典型游戏场景库（Typical Game Scenarios） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-34 | `docs/06_process/34_uat_plan_template.md` | 验收测试计划模板（UAT Plan Template） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-35 | `docs/06_process/35_uat_spec_template.md` | 验收测试规格书模板（UAT Spec Template） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-36 | `docs/06_process/36_project_plan.md` | GVPE 项目计划（Project Plan） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-37 | `docs/06_process/37_pr_template.md` | Pull Request 模板（PR Template） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-38 | `docs/06_process/38_code_review_checklist.md` | Code Review 详细清单（Code Review Checklist） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-39 | `docs/06_process/39_release_checklist.md` | Release Checklist(发布检查清单) | 0 | 1 | 仅文档互引 |
| GVPE-DOC-40 | `docs/06_process/40_postmortem_template.md` | 事故复盘模板（Postmortem Template） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-41 | `docs/06_process/41_design_review_template.md` | 设计评审模板（Design Review Template） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-42 | `docs/06_process/42_change_request_form.md` | 变更请求单（Change Request Form, CR） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-43 | `docs/06_process/43_hypercare_plan_template.md` | Hypercare 计划模板（Hypercare Plan Template） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-44 | `docs/06_process/44_hotfix_runbook.md` | Hotfix Runbook（紧急修复操作手册） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-45 | `docs/06_process/45_retrospective_template.md` | 回顾模板（Retrospective / KPT Template） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-46 | `docs/06_process/46_closure_report_template.md` | 项目完成报告 / 收尾报告模板（Closure Report Template） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-47 | `docs/06_process/47_kt_plan_template.md` | 知识移交计划模板（Knowledge Transfer Plan Template） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-48 | `docs/06_process/48_acceptance_certificate_template.md` | 验收证书模板（Acceptance Certificate Template） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-49 | `docs/06_process/49_meeting_notes_template.md` | 会议纪要模板（Meeting Notes Template） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-50 | `docs/06_process/50_status_report_template.md` | 状态报告模板（Status Report Template） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-51 | `docs/06_process/51_wbs_template.md` | WBS 模板（Work Breakdown Structure Template） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-52 | `docs/06_process/52_security_advisory_response.md` | 安全公告响应程序（Security Advisory Response Procedure） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-53 | `docs/06_process/53_test_summary_report_template.md` | 测试总结报告模板（Test Summary Report Template） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-54 | `docs/06_process/54_qa_audit_report_template.md` | 质量审计报告模板（QA Audit Report Template） | 0 | 1 | 仅文档互引 |
| GVPE-DOC-55 | `docs/04_detailed_design/55_error_code_catalog.md` | 错误码目录（Error Code Catalog） | 2 | 2 | 已连通 |
| GVPE-DOC-56 | `docs/04_detailed_design/56_logging_design.md` | 日志与可观测性设计（Logging & Observability Design） | 0 | 2 | 仅文档互引 |
| GVPE-DOC-57 | `docs/04_detailed_design/57_coding_standards.md` | 编码标准（Coding Standards） | 0 | 5 | 仅文档互引 |
| GVPE-DOC-58 | `docs/04_detailed_design/58_data_layout_atlas.md` | 数据布局图谱（Data Layout Atlas） | 2 | 2 | 已连通 |
| GVPE-DOC-59 | `docs/04_detailed_design/59_algorithm_pseudocode_atlas.md` | 算法伪代码图谱（Algorithm Pseudocode Atlas） | 0 | 2 | 仅文档互引 |
| GVPE-DOC-60 | `docs/04_detailed_design/60_module_dependency_matrix.md` | 模块依赖矩阵（Module Dependency Matrix） | 0 | 2 | 仅文档互引 |
| GVPE-DOC-61 | `docs/04_detailed_design/61_performance_engineering.md` | 性能工程（Performance Engineering） | 0 | 2 | 仅文档互引 |
| GVPE-DOC-62 | `docs/04_detailed_design/62_unsafe_inventory.md` | Unsafe 块清单（Unsafe Inventory） | 0 | 3 | 仅文档互引 |
| GVPE-DOC-63 | `docs/02_modules/63_v0.8_api_surface.md` | GVPE v0.8 API Surface 详细设计（v0.8 API 表面详细设计书） | 0 | 2 | 仅文档互引 |
| GVPE-DOC-64 | `docs/02_modules/64_shape_basic_design.md` | GVPE — Basic Shapes Detailed Design（基礎形狀詳細設計） | 5 | 2 | 已连通 |
| GVPE-DOC-65 | `docs/06_process/65_wbs_5d_baseline.md` | 5D 追踪闭环落地 WBS（Work Breakdown Structure） | 0 | 2 | 仅文档互引 |
| GVPE-DOC-66 | `docs/06_process/66_faq.md` | GVPE 集成方 FAQ | 0 | 1 | 仅文档互引 |

## 5. 反向矩阵：实现文件 → 引用的设计文档

| 实现文件 | 引用的文档编号 | 引用次数 |
|---|---|---|
| `crates/gvpe-collision/src/broad_phase.rs` | GVPE-DOC-06 | 1 |
| `crates/gvpe-collision/src/bvh.rs` | GVPE-DOC-06 | 1 |
| `crates/gvpe-collision/src/epa.rs` | GVPE-DOC-06 | 1 |
| `crates/gvpe-collision/src/lib.rs` | GVPE-DOC-06 | 1 |
| `crates/gvpe-collision/src/manifold.rs` | GVPE-DOC-06 | 1 |
| `crates/gvpe-collision/src/narrow_phase.rs` | GVPE-DOC-06 | 1 |
| `crates/gvpe-collision/src/sat.rs` | GVPE-DOC-06 | 1 |
| `crates/gvpe-collision/src/shape.rs` | GVPE-DOC-06 | 1 |
| `crates/gvpe-constraint/Cargo.toml` | GVPE-DOC-07, GVPE-DOC-18 | 2 |
| `crates/gvpe-constraint/src/config.rs` | GVPE-DOC-07 | 1 |
| `crates/gvpe-constraint/src/contact.rs` | GVPE-DOC-06, GVPE-DOC-17 | 2 |
| `crates/gvpe-constraint/src/frame.rs` | GVPE-DOC-18 | 1 |
| `crates/gvpe-constraint/src/joint.rs` | GVPE-DOC-18 | 5 |
| `crates/gvpe-constraint/src/lib.rs` | GVPE-DOC-07, GVPE-DOC-17, GVPE-DOC-18 | 7 |
| `crates/gvpe-constraint/src/tests.rs` | GVPE-DOC-18 | 1 |
| `crates/gvpe-constraint/src/warm_start.rs` | GVPE-DOC-07, GVPE-DOC-17 | 2 |
| `crates/gvpe-core/src/descriptor.rs` | GVPE-DOC-04, GVPE-DOC-05, GVPE-DOC-06, GVPE-DOC-17 | 6 |
| `crates/gvpe-core/src/error.rs` | GVPE-DOC-55 | 1 |
| `crates/gvpe-core/src/lib.rs` | GVPE-DOC-17, GVPE-DOC-55 | 2 |
| `crates/gvpe-core/src/marker.rs` | GVPE-DOC-02, GVPE-DOC-03, GVPE-DOC-09 | 5 |
| `crates/gvpe-core/src/profile.rs` | GVPE-DOC-17, GVPE-DOC-58 | 4 |
| `crates/gvpe-ffi/Cargo.toml` | GVPE-DOC-10 | 1 |
| `crates/gvpe-ffi/src/lib.rs` | GVPE-DOC-10 | 5 |
| `crates/gvpe-graph/Cargo.toml` | GVPE-DOC-03 | 1 |
| `crates/gvpe-graph/src/edge.rs` | GVPE-DOC-02, GVPE-DOC-03 | 10 |
| `crates/gvpe-graph/src/error.rs` | GVPE-DOC-16 | 1 |
| `crates/gvpe-graph/src/graph.rs` | GVPE-DOC-03 | 2 |
| `crates/gvpe-graph/src/lib.rs` | GVPE-DOC-02, GVPE-DOC-03 | 7 |
| `crates/gvpe-graph/src/node.rs` | GVPE-DOC-03 | 1 |
| `crates/gvpe-graph/src/walker.rs` | GVPE-DOC-03 | 1 |
| `crates/gvpe-island/Cargo.toml` | GVPE-DOC-09 | 1 |
| `crates/gvpe-island/src/islands.rs` | GVPE-DOC-09 | 4 |
| `crates/gvpe-island/src/lib.rs` | GVPE-DOC-08, GVPE-DOC-09 | 2 |
| `crates/gvpe-island/tests/proptest_determinism.rs` | GVPE-DOC-09 | 1 |
| `crates/gvpe-it/src/causal.rs` | GVPE-DOC-08 | 1 |
| `crates/gvpe-math/src/lib.rs` | GVPE-DOC-26, GVPE-DOC-58 | 3 |
| `crates/gvpe-memory/src/arena.rs` | GVPE-DOC-17 | 1 |
| `crates/gvpe-memory/src/lib.rs` | GVPE-DOC-08, GVPE-DOC-17, GVPE-DOC-26 | 4 |
| `crates/gvpe-memory/src/slab.rs` | GVPE-DOC-08 | 1 |
| `crates/gvpe-runtime/Cargo.toml` | GVPE-DOC-17 | 1 |
| `crates/gvpe-runtime/src/lib.rs` | GVPE-DOC-09, GVPE-DOC-17 | 2 |
| `crates/gvpe-runtime/tests/hinge_joint.rs` | GVPE-DOC-18 | 1 |
| `crates/gvpe-scheduler/Cargo.toml` | GVPE-DOC-09 | 1 |
| `crates/gvpe-scheduler/src/lib.rs` | GVPE-DOC-09 | 1 |
| `crates/gvpe-shape/src/convex.rs` | GVPE-DOC-64 | 1 |
| `crates/gvpe-shape/src/lib.rs` | GVPE-DOC-20, GVPE-DOC-64 | 5 |
| `crates/gvpe-shape/src/shape.rs` | GVPE-DOC-64 | 1 |
| `crates/gvpe-solver/src/body.rs` | GVPE-DOC-04, GVPE-DOC-07 | 4 |
| `crates/gvpe-solver/src/constraint.rs` | GVPE-DOC-07 | 2 |
| `crates/gvpe-solver/src/friction.rs` | GVPE-DOC-07 | 2 |
| `crates/gvpe-solver/src/lib.rs` | GVPE-DOC-07 | 2 |
| `crates/gvpe-solver/src/sleep.rs` | GVPE-DOC-07 | 2 |
| `crates/gvpe-solver/src/solver.rs` | GVPE-DOC-07 | 2 |

## 6. 章节锚点覆盖

带 `§` 章节锚点的引用：384 / 1105（34.8%）

带链接目标的引用：23 / 1105

