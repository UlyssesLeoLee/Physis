/**
 * canonical_engineering_model — TypeScript 型定义
 * 对应 v10.0 规格 `canonical_engineering_model.records` 与 `graph_requirements`。
 *
 * 诚实性约束（implementation_gate）：
 *  - `implementation: 'Implemented'` 仅在有目标工程代码 path:startLine-endLine + revision 时可用。
 *  - 本图集无目标源码输入，因此一切事实节点只能是 'Designed' | 'Inferred' | 'Absent'。
 *  - `existence_0d` 的 'Unknown' 不得被自动当作 'Absent'。
 */

/* ---------- 0D 存在性 / 实现状态 / 证据类型 ---------- */
export type Existence0D = 'Present' | 'Absent' | 'Unknown';
export type Implementation = 'Implemented' | 'Designed' | 'Inferred' | 'Absent';
export type EvidenceKind =
  | 'SourceCode'
  | 'TestTrace'
  | 'RuntimeLog'
  | 'Document'
  | 'PublicObservation'
  | 'UserRequirement';
export type ScenarioOrigin = 'ObservedReplay' | 'DesignedSimulation' | 'HypotheticalExperiment';

export type VerificationStatus = 'PASS' | 'FAIL' | 'NOT_TESTED' | 'DEGRADED' | 'BLOCKED' | 'FLAKY_UNRESOLVED';

/* ---------- 证据 ---------- */
export interface Evidence {
  id: string; // EV-xxxx
  kind: EvidenceKind;
  /** 人类可读定位：源码 path:startLine-endLine / 文档章节 / URL */
  locator: string;
  /** revision：仓库 commit SHA 或文档版本 */
  revision: string;
  excerpt?: string;
  /** 是否为图集自述（Design 文档）而非外部事实 */
  authoredByAtlas: boolean;
}

/* ---------- 需求 / 提示词 ---------- */
export interface Requirement {
  id: string; // REQ-xxxx
  intent: string;
  measurableAcceptance: string[];
  nonGoals: string[];
  provenance: string; // 来源标识（本次为 Atlas 自述）
  evidenceIds: string[];
  affectedDimensions: DimensionId[];
  linkedTestIds: string[];
}

export interface Prompt {
  id: string; // PR-xxxx
  version: string;
  objective: string;
  requirementIds: string[];
  nodeEdgeIds: string[];
  caseIds: string[];
  inputs: string;
  constraints: string[];
  outputs: string;
  acceptance: string[];
  evidenceIds: string[];
  /** v1.0 之前的版本快照，用于版本差分 */
  revisions: PromptRevision[];
}

export interface PromptRevision {
  version: string;
  at: string; // ISO8601
  objective: string;
  note: string;
}

/* ---------- 决策 ---------- */
export interface Decision {
  id: string; // DEC-xxxx
  title: string;
  context: string;
  choice: string;
  alternatives: string[];
  consequences: string;
  status: 'Accepted' | 'Proposed' | 'Superseded';
  evidenceIds: string[];
}

/* ---------- 图元素 ---------- */
export type NodeKind =
  | 'Actor' | 'Input' | 'Processor' | 'Decision' | 'Storage'
  | 'Message' | 'Interface' | 'Security' | 'Agent' | 'Composition' | 'Output';

export type DomainId =
  | 'Core' | 'Interaction' | 'Data' | 'Security' | 'Intelligence'
  | 'Infrastructure' | 'External' | 'Operations' | 'Unknown';

export type RingState =
  | 'Idle' | 'Running' | 'Waiting' | 'Completed' | 'Failed' | 'Recovered' | 'Rejected' | 'Unknown';

export interface GraphNode {
  id: string; // ND-xxxx
  kind: NodeKind;
  name: string;
  qualifiedName: string;
  role: string;
  domainId: DomainId;
  parentId: string | null;
  portIds: string[];
  properties: Record<string, unknown>;
  verification: VerificationStatus;
  evidenceIds: string[];
  /** 3D 空间投影（由 spatial.json 持有，此处仅引用） */
  spaceRef?: { building: string; floor: string; room: string };
}

export type EdgeType =
  | 'Synchronous' | 'Asynchronous' | 'Data' | 'Control' | 'Dependency'
  | 'Composition' | 'Association' | 'Inheritance' | 'Realization' | 'Message';

export interface GraphEdge {
  id: string; // ED-xxxx
  sourceId: string;
  targetId: string;
  sourcePortId: string | null;
  targetPortId: string | null;
  type: EdgeType;
  directed: boolean;
  guardId: string | null;
  /**
   * この辺を送信する前提となる|source 側のイベント名。
   * 未達なら辺は保留され、該当イベントを受領した時点で送出される。
   * （同期呼び出しの応答やゲート条件的表达）
   */
  requires?: string;
  properties: Record<string, unknown>;
  verification: VerificationStatus;
  evidenceIds: string[];
}

export interface GraphPort {
  id: string; // PT-xxxx
  nodeId: string;
  name: string;
  direction: 'In' | 'Out' | 'InOut';
  type: string;
}

/* ---------- 容器 / 空间 ---------- */
export interface Container {
  id: string; // CT-xxxx
  kind: 'System' | 'Building' | 'Floor' | 'Room';
  name: string;
  parentId: string | null;
  nodeIds: string[];
  /** 语义投影说明：容器按实际系统语义投影，不冒充物理部署事实 */
  semanticNote: string;
}

/* ---------- 图 / 屏幕 / 组件 ---------- */
export type DiagramType =
  | 'UML_Class' | 'UML_Component' | 'UML_Package' | 'UML_Sequence' | 'UML_State'
  | 'UML_Activity' | 'UML_Deployment' | 'UML_UseCase' | 'ER' | 'DFD'
  | 'BPMN' | 'Security' | 'Network' | 'DataFlow';

export interface Diagram {
  id: string; // DG-xxxx
  type: DiagramType;
  title: string;
  /** 参与该图的具体元素 ID（不可用"全部"糊弄） */
  elementIds: string[];
  layout: DiagramLayout;
  revision: string;
  evidenceIds: string[];
}

export interface DiagramLayout {
  kind: 'auto' | 'manual';
  positions: Record<string, { x: number; y: number }>;
}

export interface Screen {
  id: string; // SC-xxxx
  name: string;
  route: string;
  requirementIds: string[];
  componentIds: string[];
  states: string[];
}

export interface Component {
  id: string; // CP-xxxx
  name: string;
  category: 'widget';
  widgetType: string;
  props: Record<string, unknown>;
  screenIds: string[];
}

/* ---------- 工作流 / 状态机 ---------- */
export interface Workflow {
  id: string; // WF-xxxx
  name: string;
  steps: { seq: number; nodeId: string; action: string; guardId?: string }[];
}

export interface StateMachine {
  id: string; // SM-xxxx
  name: string;
  nodeId: string;
  initial: string;
  states: string[];
  transitions: {
    id: string; // TR-xxxx
    from: string;
    to: string;
    event: string;
    guardId?: string;
    /** 规则时限（毫秒），用于 timeout 判定 */
    timeoutMs?: number;
    action?: string;
  }[];
}

/* ---------- 事件规则 / Trace ---------- */
export interface EventRule {
  id: string; // RL-xxxx
  /** 规则匹配的节点/边 */
  scope: { nodeIds?: string[]; edgeIds?: string[] };
  /** 触发条件（声明式） */
  when: { state?: RingState; event?: string; guard?: string };
  then: {
    setState?: RingState;
    emit?: string;
    /** 応答イベントを配送する先ノード（未指定なら出辺の第一宛先） */
    emitTo?: string;
    /** 故障が注入された場合に代わりに発火するイベント（肯定/否定の分岐） */
    altEmit?: string;
    delayMs?: number;
    fail?: boolean;
  };
  /** 重试策略 */
  retry?: { max: number; backoffMs: number[]; /** リトライ時に再発行する元イベント名 */ origin?: string };
  timeoutMs?: number;
  description: string;
  evidenceIds: string[];
}

export interface EventTrace {
  eventId: string; // EVE-xxxx
  caseId: string;
  logicalTime: number;
  sequence: number;
  sourceNodeId: string | null;
  targetNodeId: string | null;
  edgeId: string | null;
  previousState: RingState | null;
  nextState: RingState | null;
  ruleId: string | null;
  evidenceIds: string[];
}

/* ---------- Case ---------- */
export type CaseKind =
  | 'Normal' | 'Abnormal' | 'Boundary' | 'Concurrent' | 'Delay' | 'Timeout'
  | 'DuplicateDelivery' | 'OutOfOrder' | 'FailurePropagation' | 'Retry'
  | 'Recovery' | 'Compensation' | 'ResourceContention' | 'Combined';

export interface Case {
  id: string; // CS-xxxx
  kind: CaseKind;
  name: string;
  origin: ScenarioOrigin;
  description: string;
  /** 该 Case 的初始触发节点与事件 */
  trigger: { nodeId: string; event: string };
  /** 期望结果（作为断言） */
  expectedOutcome: string;
  requirementIds: string[];
  /** 注入的故障/干预（Case 级别） */
  faults: FaultInjection[];
  /**
   * 順序不同の制約。
   * 宣言したノードは waitsFor イベントを受領するまで先行イベントを保留する。
   * （エンジン側でノード ID をハードコードしないための宣言）
   */
  ordering?: { nodeId: string; waitsFor: string };
}

export interface FaultInjection {
  targetNodeId?: string;
  targetEdgeId?: string;
  type: 'Fail' | 'Delay' | 'Timeout' | 'Duplicate' | 'OutOfOrder' | 'ResourceExhaust';
  /** 逻辑延迟毫秒 */
  delayMs?: number;
  /** 持续发生次数 */
  count?: number;
  /**
   * 故障の伝播方式。
   *  - CallerRetry : 同期呼び出しの呼び出し側がタイムアウトし、リトライする（決済など）
   *  - CalleeDegrade: 被呼び出し側が自ら劣化し、呼び出しは継続する（リスク評価など）
   * 未指定は CallerRetry。
   */
  mode?: 'CallerRetry' | 'CalleeDegrade' | 'BusinessReject';
  /** CalleeDegrade のときに被呼び出し側が出すイベント名 */
  degradeEvent?: string;
}

/* ---------- 干预 / 场景差异 / 因果解释 ---------- */
export type InterventionOp =
  | 'DisableNode' | 'DisableEdge' | 'BypassNode' | 'ChangeGuard' | 'ChangeDelay'
  | 'ChangeTimeout' | 'ChangeRetry' | 'InsertElement' | 'ReplaceRoute' | 'InjectResourceFailure';

export interface Intervention {
  id: string; // IV-xxxx
  op: InterventionOp;
  targetId: string;
  /** 新插入元素的契约（InsertElement 时必填） */
  element?: CustomElement;
  /** 参数（改 guard / timeout / delay / retry） */
  params?: Record<string, unknown>;
  note: string;
}

export interface CustomElement {
  elementId: string; // XE-xxxx
  kind: string;
  typedInputPorts: { name: string; type: string }[];
  typedOutputPorts: { name: string; type: string }[];
  stateMachine: {
    initial: string;
    states: string[];
    transitions: { from: string; to: string; event: string; guardId?: string }[];
  };
  guardAst: string;
  eventHandlers: { event: string; setState?: string; emit?: string }[];
  errorRules: { on: string; setState: string }[];
  resourceLimits: { maxConcurrent?: number; timeoutMs?: number };
  terminationCondition: string;
}

export interface ScenarioGraphDelta {
  id: string; // SG-xxxx
  caseId: string;
  /** 该 delta 相对 FactGraph 的全部改动 */
  ops: Intervention[];
  /** 重写前后边对比（InsertElement / ReplaceRoute 必须留痕） */
  rewrites: EdgeRewrite[];
}

export interface EdgeRewrite {
  removedEdgeIds: string[];
  addedEdges: { id: string; sourceId: string; targetId: string; type: EdgeType; directed: boolean }[];
  reason: string;
}

export interface CausalExplanation {
  baselineConditions: string[];
  intervention: Intervention[];
  ruleIds: string[];
  firstDivergence: {
    eventId: string | null;
    logicalTime: number | null;
    aState: RingState | null;
    bState: RingState | null;
    description: string;
  };
  affectedNodeIds: string[];
  affectedEdgeIds: string[];
  propagationPath: string[];
  blocking: string[];
  feedback: string[];
  retry: string[];
  recovery: string[];
  compensation: string[];
  terminalDiff: string;
  /** 无差异时为 NO_DIFFERENCE；未执行规则时为 UNKNOWN */
  verdict: 'DIFFERENCE' | 'NO_DIFFERENCE' | 'UNKNOWN';
  assumptions: string[];
  evidenceIds: string[];
}

/* ---------- 测试 ---------- */
export interface TestContract {
  id: string; // TC-xxxx
  kind: 'UT' | 'IT' | 'ST' | 'UAT';
  title: string;
  requirementIds: string[];
  caseIds: string[];
  preconditions: string[];
  steps: string[];
  expected: string;
  status: VerificationStatus;
  /** 实际执行记录 */
  executedAt?: string;
  evidenceRefs?: string[];
}

/* ---------- 维度 ---------- */
export type DimensionId = '0D' | '1D' | '2D' | '3D' | '4D' | '5D' | 'Prototype';

/* ---------- 图算法查询结果 ---------- */
export interface GraphStats {
  nodeCount: number;
  edgeCount: number;
  portCount: number;
  selfLoopCount: number;
  multiEdgeCount: number;
  cycleCount: number;
  domains: Record<DomainId, number>;
  kinds: Record<string, number>;
}
