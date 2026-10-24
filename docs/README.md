# GVPE 设计文档索引

> 本文件由 `gvpe-trace` 生成（`cargo run -p gvpe-trace -- index`）。
> **不要手工编辑** —— 手改会在下一次生成时被覆盖，且覆盖后无痕迹。

设计文档按 `GVPE-DOC-<编号>` 标识，编号即文件名的数字前缀。代码在文档注释里用该编号回指设计依据 —— 这条链由 `gvpe-trace` 门禁机检（见 `docs/07_traceability/TRACEABILITY.md`）。

## `docs/00_foundation/`

| 编号 | 文档 | 标题 | 代码引用 |
|---|---|---|---|
| GVPE-DOC-00 | [`00_vision.md`](docs/00_foundation/00_vision.md) | GVPE — Vision（要件定義書） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-01 | [`01_requirements.md`](docs/00_foundation/01_requirements.md) | GVPE — Requirements（要件定義書） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-02 | [`02_physics_ontology.md`](docs/00_foundation/02_physics_ontology.md) | GVPE — Physics Ontology（要件定義書） | 6 |

## `docs/01_architecture/`

| 编号 | 文档 | 标题 | 代码引用 |
|---|---|---|---|
| GVPE-DOC-03 | [`03_graph_schema.md`](docs/01_architecture/03_graph_schema.md) | GVPE — Graph Schema（基本設計書） | 20 |
| GVPE-DOC-04 | [`04_architecture.md`](docs/01_architecture/04_architecture.md) | GVPE — Architecture（基本設計書） | 3 |
| GVPE-DOC-05 | [`05_runtime_design.md`](docs/01_architecture/05_runtime_design.md) | GVPE — Runtime Design（基本設計書） | 1 |
| GVPE-DOC-08 | [`08_memory_design.md`](docs/01_architecture/08_memory_design.md) | GVPE — Memory Design（基本設計書） | 5 |
| GVPE-DOC-09 | [`09_parallel_design.md`](docs/01_architecture/09_parallel_design.md) | GVPE — Parallel Design（基本設計書） | 11 |

## `docs/02_modules/`

| 编号 | 文档 | 标题 | 代码引用 |
|---|---|---|---|
| GVPE-DOC-06 | [`06_collision_design.md`](docs/02_modules/06_collision_design.md) | GVPE — Collision Design（基本設計書） | 10 |
| GVPE-DOC-07 | [`07_solver_design.md`](docs/02_modules/07_solver_design.md) | GVPE — Solver Design（基本設計書） | 16 |
| GVPE-DOC-10 | [`10_ffi_design.md`](docs/02_modules/10_ffi_design.md) | GVPE — FFI 设计（C ABI 設計）（基本設計書） | 6 |
| GVPE-DOC-11 | [`11_vector_design.md`](docs/02_modules/11_vector_design.md) | GVPE — 向量空间设计（ベクトル空間設計）（基本設計書） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-12 | [`12_energy_wave_field_design.md`](docs/02_modules/12_energy_wave_field_design.md) | GVPE — 能量 / 波 / 场 / 过程 扩展设计（基本設計書） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-18 | [`18_joints_ccd_design.md`](docs/02_modules/18_joints_ccd_design.md) | GVPE — Joints & CCD Detailed Design（ジョイント・CCD 詳細設計書） | 10 |
| GVPE-DOC-19 | [`19_softbody_xpbd_design.md`](docs/02_modules/19_softbody_xpbd_design.md) | GVPE — XPBD / Rope / Cloth / SoftBody / Particle Detailed Design（詳細設計書） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-20 | [`20_shape_advanced_design.md`](docs/02_modules/20_shape_advanced_design.md) | GVPE — Advanced Shapes & GJK/EPA Detailed Design（詳細設計書） | 2 |
| GVPE-DOC-22 | [`22_vector_detailed_design.md`](docs/02_modules/22_vector_detailed_design.md) | GVPE — Vector Space Detailed Design（詳細設計書） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-23 | [`23_energy_wave_field_process_algorithms.md`](docs/02_modules/23_energy_wave_field_process_algorithms.md) | GVPE — Energy / Wave / Field / Process Runtime Algorithms（詳細設計書） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-24 | [`24_fluid_fem_reservation_design.md`](docs/02_modules/24_fluid_fem_reservation_design.md) | GVPE — Fluid & FEM Interface Reservation（詳細設計書） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-63 | [`63_v0.8_api_surface.md`](docs/02_modules/63_v0.8_api_surface.md) | GVPE v0.8 API Surface 详细设计（v0.8 API 表面详细设计书） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-64 | [`64_shape_basic_design.md`](docs/02_modules/64_shape_basic_design.md) | GVPE — Basic Shapes Detailed Design（基礎形狀詳細設計） | 5 |

## `docs/03_cross_cutting/`

| 编号 | 文档 | 标题 | 代码引用 |
|---|---|---|---|
| GVPE-DOC-14 | [`14_performance_budget.md`](docs/03_cross_cutting/14_performance_budget.md) | GVPE — 性能预算（性能予算）（基本設計書） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-15 | [`15_testing_strategy.md`](docs/03_cross_cutting/15_testing_strategy.md) | GVPE — 测试策略（テスト戦略）（基本設計書） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-16 | [`16_dependency_license.md`](docs/03_cross_cutting/16_dependency_license.md) | GVPE — 依赖与许可证审查（依存関係・ライセンス審査）（基本設計書） | 1 |
| GVPE-DOC-26 | [`26_tech_selection.md`](docs/03_cross_cutting/26_tech_selection.md) | GVPE — 技术选型（基本設計書） | 3 |
| GVPE-DOC-27 | [`27_qa_register.md`](docs/03_cross_cutting/27_qa_register.md) | GVPE — 实施前 QA 登记表（基本設計書） ⚠ 未被代码引用 | 0 |

## `docs/04_detailed_design/`

| 编号 | 文档 | 标题 | 代码引用 |
|---|---|---|---|
| GVPE-DOC-17 | [`17_detailed_design.md`](docs/04_detailed_design/17_detailed_design.md) | GVPE — Detailed Design（詳細設計書） | 14 |
| GVPE-DOC-21 | [`21_graph_compiler_detailed_design.md`](docs/04_detailed_design/21_graph_compiler_detailed_design.md) | GVPE — Graph Store & Compiler Detailed Design（詳細設計書） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-25 | [`25_gpu_backend_detailed_design.md`](docs/04_detailed_design/25_gpu_backend_detailed_design.md) | GVPE — GPU Compute Backend Detailed Design（詳細設計書） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-55 | [`55_error_code_catalog.md`](docs/04_detailed_design/55_error_code_catalog.md) | 错误码目录（Error Code Catalog） | 2 |
| GVPE-DOC-56 | [`56_logging_design.md`](docs/04_detailed_design/56_logging_design.md) | 日志与可观测性设计（Logging & Observability Design） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-57 | [`57_coding_standards.md`](docs/04_detailed_design/57_coding_standards.md) | 编码标准（Coding Standards） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-58 | [`58_data_layout_atlas.md`](docs/04_detailed_design/58_data_layout_atlas.md) | 数据布局图谱（Data Layout Atlas） | 2 |
| GVPE-DOC-59 | [`59_algorithm_pseudocode_atlas.md`](docs/04_detailed_design/59_algorithm_pseudocode_atlas.md) | 算法伪代码图谱（Algorithm Pseudocode Atlas） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-60 | [`60_module_dependency_matrix.md`](docs/04_detailed_design/60_module_dependency_matrix.md) | 模块依赖矩阵（Module Dependency Matrix） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-61 | [`61_performance_engineering.md`](docs/04_detailed_design/61_performance_engineering.md) | 性能工程（Performance Engineering） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-62 | [`62_unsafe_inventory.md`](docs/04_detailed_design/62_unsafe_inventory.md) | Unsafe 块清单（Unsafe Inventory） ⚠ 未被代码引用 | 0 |

## `docs/05_future/`

| 编号 | 文档 | 标题 | 代码引用 |
|---|---|---|---|
| GVPE-DOC-13 | [`13_3dgs_future_design.md`](docs/05_future/13_3dgs_future_design.md) | GVPE — 3DGS 物理反演未来设计（基本設計書） ⚠ 未被代码引用 | 0 |

## `docs/06_process/`

| 编号 | 文档 | 标题 | 代码引用 |
|---|---|---|---|
| GVPE-DOC-28 | [`28_workflow.md`](docs/06_process/28_workflow.md) | GVPE — 工程工作流基线（基本設計書） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-29 | [`29_unit_test_spec_template.md`](docs/06_process/29_unit_test_spec_template.md) | 单元测试规格书模板（Unit Test Spec Template） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-30 | [`30_integration_test_spec_template.md`](docs/06_process/30_integration_test_spec_template.md) | 集成测试规格书模板（Integration Test Spec Template） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-31 | [`31_pilot_integration_agreement.md`](docs/06_process/31_pilot_integration_agreement.md) | 集成方 Pilot 协议模板（Integration Partner Pilot Agreement） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-32 | [`32_system_test_spec_template.md`](docs/06_process/32_system_test_spec_template.md) | 系统测试规格书模板（System Test Spec Template） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-33 | [`33_typical_game_scenarios.md`](docs/06_process/33_typical_game_scenarios.md) | 典型游戏场景库（Typical Game Scenarios） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-34 | [`34_uat_plan_template.md`](docs/06_process/34_uat_plan_template.md) | 验收测试计划模板（UAT Plan Template） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-35 | [`35_uat_spec_template.md`](docs/06_process/35_uat_spec_template.md) | 验收测试规格书模板（UAT Spec Template） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-36 | [`36_project_plan.md`](docs/06_process/36_project_plan.md) | GVPE 项目计划（Project Plan） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-37 | [`37_pr_template.md`](docs/06_process/37_pr_template.md) | Pull Request 模板（PR Template） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-38 | [`38_code_review_checklist.md`](docs/06_process/38_code_review_checklist.md) | Code Review 详细清单（Code Review Checklist） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-39 | [`39_release_checklist.md`](docs/06_process/39_release_checklist.md) | Release Checklist(发布检查清单) ⚠ 未被代码引用 | 0 |
| GVPE-DOC-40 | [`40_postmortem_template.md`](docs/06_process/40_postmortem_template.md) | 事故复盘模板（Postmortem Template） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-41 | [`41_design_review_template.md`](docs/06_process/41_design_review_template.md) | 设计评审模板（Design Review Template） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-42 | [`42_change_request_form.md`](docs/06_process/42_change_request_form.md) | 变更请求单（Change Request Form, CR） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-43 | [`43_hypercare_plan_template.md`](docs/06_process/43_hypercare_plan_template.md) | Hypercare 计划模板（Hypercare Plan Template） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-44 | [`44_hotfix_runbook.md`](docs/06_process/44_hotfix_runbook.md) | Hotfix Runbook（紧急修复操作手册） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-45 | [`45_retrospective_template.md`](docs/06_process/45_retrospective_template.md) | 回顾模板（Retrospective / KPT Template） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-46 | [`46_closure_report_template.md`](docs/06_process/46_closure_report_template.md) | 项目完成报告 / 收尾报告模板（Closure Report Template） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-47 | [`47_kt_plan_template.md`](docs/06_process/47_kt_plan_template.md) | 知识移交计划模板（Knowledge Transfer Plan Template） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-48 | [`48_acceptance_certificate_template.md`](docs/06_process/48_acceptance_certificate_template.md) | 验收证书模板（Acceptance Certificate Template） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-49 | [`49_meeting_notes_template.md`](docs/06_process/49_meeting_notes_template.md) | 会议纪要模板（Meeting Notes Template） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-50 | [`50_status_report_template.md`](docs/06_process/50_status_report_template.md) | 状态报告模板（Status Report Template） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-51 | [`51_wbs_template.md`](docs/06_process/51_wbs_template.md) | WBS 模板（Work Breakdown Structure Template） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-52 | [`52_security_advisory_response.md`](docs/06_process/52_security_advisory_response.md) | 安全公告响应程序（Security Advisory Response Procedure） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-53 | [`53_test_summary_report_template.md`](docs/06_process/53_test_summary_report_template.md) | 测试总结报告模板（Test Summary Report Template） ⚠ 未被代码引用 | 0 |
| GVPE-DOC-54 | [`54_qa_audit_report_template.md`](docs/06_process/54_qa_audit_report_template.md) | 质量审计报告模板（QA Audit Report Template） ⚠ 未被代码引用 | 0 |

## 相关产物

- 追踪矩阵（机器生成）：[`docs/07_traceability/TRACEABILITY.md`](07_traceability/TRACEABILITY.md)

