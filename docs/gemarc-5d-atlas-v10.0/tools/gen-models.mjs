/**
 * モデルエクスポート。
 * src/model/factory.ts（唯一の事実源）をバンドルし、v10 が要求する
 * models/*.json 12 ファイル + design-system/*.json 2 ファイルを書き出す。
 * index.html にインラインするデータもここと同じ生成物を使う（乖離防止）。
 */

import { build } from 'esbuild';
import { writeFile, mkdir } from 'node:fs/promises';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');

/* ---------- factory.ts を ESM にバンドルして読み込む ---------- */
const res = await build({
  entryPoints: [join(ROOT, 'src/model/factory.ts')],
  bundle: true,
  format: 'esm',
  target: ['es2020'],
  platform: 'neutral',
  write: false,
  logLevel: 'warning',
});
const code = res.outputFiles[0].text;
const mod = await import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
const { MODEL } = mod;

const protoRes = await build({
  entryPoints: [join(ROOT, 'src/model/prototype.ts')],
  bundle: true,
  format: 'esm',
  target: ['es2020'],
  platform: 'neutral',
  write: false,
  logLevel: 'warning',
});
const protoCode = protoRes.outputFiles[0].text;
const protoMod = await import('data:text/javascript;base64,' + Buffer.from(protoCode).toString('base64'));

const j = (o) => JSON.stringify(o, null, 2) + '\n';

await mkdir(join(ROOT, 'models'), { recursive: true });
await mkdir(join(ROOT, 'design-system'), { recursive: true });

const files = {
  'models/architecture.json': j({
    version: MODEL.meta.atlasVersion,
    truthStatus: MODEL.meta.truthStatus,
    truthNote: MODEL.meta.truthNote,
    containers: MODEL.containers,
    nodes: MODEL.nodes,
    ports: MODEL.ports,
    edges: MODEL.edges,
    apis: MODEL.apis,
    dbTables: MODEL.dbTables,
    decisions: MODEL.decisions,
    workflows: MODEL.workflows,
    stateMachines: MODEL.stateMachines,
  }),
  'models/evidence.json': j({ version: MODEL.meta.atlasVersion, evidence: MODEL.evidence }),
  'models/schema.json': j({
    version: MODEL.meta.atlasVersion,
    note: 'canonical_engineering_model のレコード型。実装状態は Implemented/Designed/Inferred/Absent。',
    records: ['SourceRevision', 'Evidence', 'Requirement', 'Prompt', 'Decision', 'Node', 'Edge', 'Port', 'Container', 'Diagram', 'Screen', 'Component', 'Workflow', 'StateMachine', 'EventRule', 'EventTrace', 'Case', 'Intervention', 'ScenarioGraphDelta', 'CausalExplanation', 'Test'],
    graphRequirements: ['MultiEdge', 'SelfLoop', 'Directed', 'Undirected', 'TypedPorts', 'StableIDs', 'SubgraphProjection', 'Cycles', 'DependencyPaths', 'ImpactTraversal'],
    splitModels: ['FactGraph', 'DiagramModel', 'SpatialProjection', 'RuntimeSnapshot', 'EventQueue', 'ScenarioGraphDelta', 'VisualState'],
  }),
  'models/diagram-definitions.json': j({ version: MODEL.meta.atlasVersion, diagrams: MODEL.diagrams }),
  'models/information-placement.yaml': [
    '# 情報配置マトリクス（v10 requirements_and_information_architecture.placement）',
    '# 0D は内部存在性ゲートでページを持たない。Prototype は第 6 次元ではない。',
    '# 注意: 実行時の MODEL.placement と同一の値を構造化して保持する（コメント依存にしない）。',
    'version: "v10.0"',
    'placement:',
    ...MODEL.placement.flatMap((p) => [
      `  - dimension: "${p.dimension}"`,
      `    page: "${p.page}"`,
      `    purpose: "${String(p.purpose).replace(/"/g, '\\"')}"`,
      `    nav: ${p.nav ? 'true' : 'false'}`,
    ]),
    '',
  ].join('\n'),
  'models/prompts.json': j({ version: MODEL.meta.atlasVersion, prompts: MODEL.prompts, requirements: MODEL.requirements }),
  'models/spatial.json': j({ version: MODEL.meta.atlasVersion, handedness: { x: 'right', y: 'up', z: 'forward' }, ...MODEL.spatial }),
  'models/cases.json': j({ version: MODEL.meta.atlasVersion, cases: MODEL.cases, rules: MODEL.rules, tests: MODEL.tests }),
  'models/causal-rules.json': j({
    version: MODEL.meta.atlasVersion,
    rules: MODEL.rules,
    interventions: MODEL.interventions,
    customElements: MODEL.customElements,
    scenarioDeltas: MODEL.scenarioDeltas,
  }),
  'models/scenario-deltas.json': j({ version: MODEL.meta.atlasVersion, deltas: MODEL.scenarioDeltas }),
  'models/prototype.json': j({
    version: 'prototype-v1',
    pages: protoMod.PROTO_PAGES,
    guards: protoMod.PROTO_GUARDS,
    variants: protoMod.PROTO_VARIANTS,
  }),
  'models/traceability.json': j({ version: MODEL.meta.atlasVersion, rows: MODEL.traceability }),
  'design-system/tokens.json': j({
    identity: 'Quiet Precision',
    base: {
      background: '#0B1220', surface: '#121D2E', raised: '#1C2A3D',
      primary_text: '#E8EFF7', secondary_text: '#AAB9CB', focus: '#5AC7C3',
      information: '#82ADFA', success: '#74CA9D', warning: '#F0BA63', failure: '#F08886',
      muted_edge: '#40536A',
    },
    domainPalette: {
      Core: '#4C83FF', Interaction: '#19AFA3', Data: '#32B67A', Security: '#E8B34F',
      Intelligence: '#A276E8', Infrastructure: '#8397B7', External: '#38A6D6',
      Operations: '#D87792', Unknown: '#81909F',
    },
    spacing: [4, 8, 12, 16, 24, 32],
    sizing: { header_height: '60px', left_sidebar: '256px', right_inspector: '360px', min_canvas_width: '480px', timeline_height: '136px', control_height: '36px' },
    typography: { caption: '12/18px', small: '13/20px', body: '14/22px', subtitle: '16/24px', heading: '20/28px', title: '28/36px' },
    component: { radius_sm: '6px', radius_md: '10px', radius_lg: '14px', stroke: '1px', focus_ring: '2px' },
    motion: { micro: '140ms', standard: '220ms', spatial: '320ms', easing: 'ease-out', reduced_motion: '0ms or minimal fade' },
  }),
  'design-system/visual-dictionary.json': j({
    gemstoneRoles: {
      Actor: '放射圆形', Input: '水滴切割', Processor: '六棱柱', Decision: '双锥八面体',
      Storage: '阶梯矩形', Message: '橄榄梭形', Interface: '三角晶体', Security: '盾形',
      Agent: '五角晶体', Composition: '皇冠晶体', Output: '梯形切割',
    },
    exclusiveSemantics: {
      shape: '功能角色', color: '业务领域', facet: '角色子类', ring: '运行状态',
      size: '有证据的数量指标', edge_style: '工程关系', animation: '事件/时间', causal_overlay: 'A/B 分歧或合流',
    },
    ringStates: ['Idle', 'Running', 'Waiting', 'Completed', 'Failed', 'Recovered', 'Unknown'],
    labelModes: ['Smart', 'All', 'RelatedOnly'],
    labelPriority: ['Selected', 'DirectlyRelated', 'Context', 'Unrelated'],
  }),
};

for (const [rel, content] of Object.entries(files)) {
  await writeFile(join(ROOT, rel), content, 'utf8');
}

const MODEL_JSON = JSON.stringify(MODEL);

export { MODEL_JSON, MODEL, files };

if (import.meta.url === `file://${process.argv[1]}`) {
  console.log(`[gen-models] wrote ${Object.keys(files).length} files`);
  for (const k of Object.keys(files)) console.log(`  ${k}`);
}
