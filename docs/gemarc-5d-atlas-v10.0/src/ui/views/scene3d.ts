/**
 * 3D 空間シーン — 再利用可能なコントローラ。
 *
 * v10 の継承関係:
 *   - 4D は **この 3D シーンの上**で論理時間を駆動する（同一シーン／同一モデル）
 *   - 5D は 4D エンジンと **この 3D シーン**を両-World（A/B）で再利用する
 *
 * したがって本モジュールはビューではなく **コントローラ**として実装し、
 * 3D 単独ビュー・4D 内嵌・5D A/B 分屏のいずれからでも同じコードで駆動できる。
 *
 * 重要: アニメーションは **Trace の表示**にすぎない。
 * 業務結果（どの状態がいつ成立するか）は決定論イベントエンジンが決める。
 */

import * as THREE from 'three';
import { MODEL } from '../../model/factory';
import { h, clear, store, DOMAIN_COLOR, KIND_LABEL } from '../state';
import type { EventTrace, RingState } from '../../model/types';

const SPATIAL = MODEL.spatial;

/** 照明・材質はロールovingテーブル（v10 spatial_visual_standard） */
const RING_COLOR_HEX: Record<RingState, number> = {
  Idle: 0x81909f, Running: 0x82adfa, Waiting: 0xf0ba63, Completed: 0x74ca9d,
  Failed: 0xf08886, Recovered: 0x5ac7c3, Rejected: 0xf0ba63, Unknown: 0x81909f,
};

export interface Scene3DOptions {
  /** 4D/5D から Trace を駆動する場合 true（時間発展 表示を有効化） */
  traceDriven?: boolean;
  /** 初期カメラ視点を指定 */
  view?: string;
  /** ヘッダに表示するラベル */
  label?: string;
}

export class Scene3D {
  readonly container: HTMLElement;
  readonly opts: Scene3DOptions;

  private renderer: THREE.WebGLRenderer | null = null;
  private scene!: THREE.Scene;
  private camera!: THREE.PerspectiveCamera;
  private nodeMeshes = new Map<string, THREE.Mesh>();
  private edgeLines = new Map<string, THREE.Line>();
  private portMeshes = new Map<string, THREE.Mesh>();
  private ringMeshes = new Map<string, THREE.Mesh>();
  private roomMeshes = new Map<string, THREE.Mesh>();
  private labelLayer!: HTMLElement;
  private labelEls = new Map<string, HTMLElement>();

  private cam = { yaw: -Math.PI / 2, pitch: 0.52, dist: 96, target: new THREE.Vector3(4, 6, 0) };
  private raf = 0;
  private ro: ResizeObserver | null = null;
  private destroyed = false;

  /** 現在の Trace と再生位置（4D/5D から駆動） */
  private trace: EventTrace[] = [];
  private traceIndex = -1;
  /** アクセント（現在のイベントが関係する node/edge） */
  private accentNodes = new Set<string>();
  private accentEdges = new Set<string>();
  /** 強制ハイライト（focus retreat と干渉表現） */
  private focusNodes: Set<string> | null = null;
  private focusEdges: Set<string> | null = null;
  /** 退避（focus retreat）が実際に適用されたノード。UI が観測する。 */
  private dimmedNodeIds = new Set<string>();
  /** B ワールド（5D 干渉適用後）で差分した node/edge */
  private divergedNodes = new Set<string>();
  private divergedEdges = new Set<string>();
  /** リング状態オーバーレイ */
  private ringStates = new Map<string, RingState>();
  /** 時刻（アニメーション用の論理時間） */
  private clock = 0;

  constructor(container: HTMLElement, opts: Scene3DOptions = {}) {
    this.container = container;
    this.opts = opts;
  }

  /* ---------------- mount ---------------- */
  mount(): boolean {
    try {
      const probe = document.createElement('canvas');
      const gl = probe.getContext('webgl2') ?? probe.getContext('webgl');
      if (!gl) throw new Error('no webgl context');
      this.renderer = new THREE.WebGLRenderer({ antialias: true, alpha: false });
    } catch {
      this.renderDegraded();
      return false;
    }

    this.scene = new THREE.Scene();
    this.scene.background = new THREE.Color(0x0b1220);

    this.camera = new THREE.PerspectiveCamera(45, 1, 0.1, 2000);
    // 左手系意味座標 +X右/+Y上/+Z前 → Three.js（右手系）へは Adapter ここで z 反転。
    const ADAPTER = { zFlip: -1 };
    this.camera.position.set(0, 42, 78);

    this.renderer.setPixelRatio(Math.min(2, window.devicePixelRatio || 1));
    this.container.append(this.renderer.domElement);

    this.scene.add(new THREE.AmbientLight(0xaab9cb, 0.55));
    const key = new THREE.DirectionalLight(0xffffff, 0.85);
    key.position.set(30, 50, 40);
    this.scene.add(key);
    const rim = new THREE.DirectionalLight(0x5ac7c3, 0.35);
    rim.position.set(-40, 20, -30);
    this.scene.add(rim);

    this.buildBuildings(ADAPTER.zFlip);
    this.buildNodes(ADAPTER.zFlip);
    this.buildEdges(ADAPTER.zFlip);
    this.buildRings(ADAPTER.zFlip);

    this.labelLayer = h('div', {
      style: 'position:absolute;inset:0;pointer-events:none;overflow:hidden',
    });
    this.container.append(this.labelLayer);

    this.bindControls();
    this.ro = new ResizeObserver(() => this.resize());
    this.ro.observe(this.container);
    this.resize();
    // コンテナがまだレイアウトされていない場合（未接続 / display:none）に
    // 1px で描画バッファ-checkboxを作るため、次フレームで必ず正寸へ校正する。
    requestAnimationFrame(() => this.resize());

    this.loop();
    return true;
  }

  private buildBuildings(zFlip: number): void {
    for (const b of SPATIAL.buildings) {
      const g = new THREE.Group();
      const w = b.size[0], h = b.size[1], d = b.size[2];
      const mesh = new THREE.Mesh(
        new THREE.BoxGeometry(w, h, d),
        new THREE.MeshStandardMaterial({ color: 0x1c2a3d, transparent: true, opacity: 0.28, roughness: 0.9, metalness: 0.05, side: THREE.DoubleSide }),
      );
      mesh.position.set(b.origin[0] + w / 2, b.origin[1] + h / 2, (b.origin[2] + d / 2) * zFlip);
      mesh.userData = { kind: 'building', id: b.id, name: b.name };
      this.scene.add(mesh);
      this.roomMeshes.set(b.id, mesh);

      const slab = new THREE.Mesh(
        new THREE.BoxGeometry(w, 0.4, d),
        new THREE.MeshStandardMaterial({ color: 0x223149, roughness: 1 }),
      );
      slab.position.set(mesh.position.x, mesh.position.y - h / 2 + 0.2, mesh.position.z);
      slab.userData = { kind: 'building', id: b.id, name: b.name };
      this.scene.add(slab);
    }

    for (const f of SPATIAL.floors) {
      const w = f.size[0], d = f.size[2];
      const mesh = new THREE.Mesh(
        new THREE.BoxGeometry(w, 0.5, d),
        new THREE.MeshStandardMaterial({ color: 0x4c83ff, transparent: true, opacity: 0.22, roughness: 0.85 }),
      );
      mesh.position.set(f.origin[0] + w / 2, f.origin[1] + 0.25, (f.origin[2] + d / 2) * zFlip);
      mesh.userData = { kind: 'floor', id: f.id, name: f.name };
      this.scene.add(mesh);
      this.roomMeshes.set(f.id, mesh);
    }

    for (const r of SPATIAL.rooms) {
      const w = r.size[0], h = r.size[1], d = r.size[2];
      const mesh = new THREE.Mesh(
        new THREE.BoxGeometry(w, h, d),
        new THREE.MeshStandardMaterial({ color: 0x19afa3, transparent: true, opacity: 0.14, roughness: 0.95, side: THREE.DoubleSide }),
      );
      mesh.position.set(r.origin[0] + w / 2, r.origin[1] + h / 2, (r.origin[2] + d / 2) * zFlip);
      mesh.userData = { kind: 'room', id: r.roomId, name: r.label };
      this.scene.add(mesh);
      this.roomMeshes.set(r.roomId, mesh);
    }
  }

  private buildNodes(zFlip: number): void {
    for (const n of MODEL.nodes) {
      const p = SPATIAL.nodePositions[n.id];
      if (!p) continue;
      const color = new THREE.Color(DOMAIN_COLOR[n.domainId] ?? '#81909F');
      const mesh = new THREE.Mesh(
        this.gemstoneGeometry(n.kind),
        new THREE.MeshStandardMaterial({ color, roughness: 0.32, metalness: 0.42, flatShading: true }),
      );
      mesh.position.set(p[0], p[1], p[2] * zFlip);
      mesh.userData = { kind: 'node', id: n.id, name: n.name, nodeKind: n.kind };
      this.scene.add(mesh);
      this.nodeMeshes.set(n.id, mesh);

      for (const port of MODEL.ports.filter((pp) => pp.nodeId === n.id)) {
        const pm = new THREE.Mesh(
          new THREE.BoxGeometry(0.55, 0.55, 0.55),
          new THREE.MeshStandardMaterial({ color: 0x5ac7c3, roughness: 0.4 }),
        );
        pm.position.set(mesh.position.x + (port.direction === 'In' ? -1.9 : 1.9), mesh.position.y + 1.1, mesh.position.z);
        pm.userData = { kind: 'port', id: port.id, name: port.name };
        this.scene.add(pm);
        this.portMeshes.set(port.id, pm);
      }
    }
  }

  private buildEdges(zFlip: number): void {
    for (const e of MODEL.edges) {
      const s = SPATIAL.nodePositions[e.sourceId];
      const t = SPATIAL.nodePositions[e.targetId];
      if (!s || !t) continue;
      const a = new THREE.Vector3(s[0], s[1], s[2] * zFlip);
      const b = new THREE.Vector3(t[0], t[1], t[2] * zFlip);
      const mid = a.clone().add(b).multiplyScalar(0.5);
      mid.y += 3.2;
      const curve = new THREE.QuadraticBezierCurve3(a, mid, b);
      const geo = new THREE.BufferGeometry().setFromPoints(curve.getPoints(40));
      const mat = new THREE.LineBasicMaterial({ color: 0x40536a, transparent: true, opacity: 0.85 });
      const line = new THREE.Line(geo, mat);
      line.userData = { kind: 'edge', id: e.id, label: String(e.properties?.label ?? e.type) };
      this.scene.add(line);
      this.edgeLines.set(e.id, line);
    }
  }

  private buildRings(zFlip: number): void {
    for (const n of MODEL.nodes) {
      const p = SPATIAL.nodePositions[n.id];
      if (!p) continue;
      const ring = new THREE.Mesh(
        new THREE.TorusGeometry(2.3, 0.11, 8, 28),
        new THREE.MeshBasicMaterial({ color: 0x81909f, transparent: true, opacity: 0.9 }),
      );
      ring.position.set(p[0], p[1], p[2] * zFlip);
      ring.rotation.x = Math.PI / 2;
      ring.visible = false;
      this.scene.add(ring);
      this.ringMeshes.set(n.id, ring);
    }
  }

  private gemstoneGeometry(kind: string): THREE.BufferGeometry {
    switch (kind) {
      case 'Actor': return new THREE.SphereGeometry(1.5, 20, 14);
      case 'Input': { const g = new THREE.ConeGeometry(1.5, 3.2, 16); g.rotateX(Math.PI); return g; }
      case 'Processor': return new THREE.CylinderGeometry(1.5, 1.5, 2.6, 6);
      case 'Decision': return new THREE.OctahedronGeometry(1.9, 0);
      case 'Storage': return new THREE.BoxGeometry(3.0, 2.0, 2.2);
      case 'Message': { const g = new THREE.SphereGeometry(1.5, 20, 14); g.scale(1.6, 0.7, 0.7); return g; }
      case 'Interface': return new THREE.TetrahedronGeometry(2.0, 0);
      case 'Security': return shieldGeometry();
      case 'Agent': return new THREE.IcosahedronGeometry(1.9, 0);
      case 'Composition': return crownGeometry();
      case 'Output': { const g = new THREE.CylinderGeometry(1.1, 1.9, 2.8, 4); g.rotateY(Math.PI / 4); return g; }
      default: return new THREE.OctahedronGeometry(1.7, 0);
    }
  }

  /* ---------------- 外部駆動 API ---------------- */

  /** 4D/5D から Trace と再生位置を設定する。 */
  setTrace(trace: EventTrace[], index: number): void {
    this.trace = trace;
    this.traceIndex = index;
    const ev = index >= 0 && index < trace.length ? trace[index] : null;
    this.accentNodes.clear();
    this.accentEdges.clear();
    if (ev) {
      if (ev.targetNodeId) this.accentNodes.add(ev.targetNodeId);
      if (ev.sourceNodeId) this.accentNodes.add(ev.sourceNodeId);
      if (ev.edgeId) this.accentEdges.add(ev.edgeId);
    }
    this.applyRingStates();
    this.applyAccent();
  }

  /** リング状態（4D/5D の実行結果）を反映する。 */
  setRingStates(states: Map<string, RingState>): void {
    this.ringStates = new Map(states);
    this.applyRingStates();
  }

  /** フォーカス強調（上位次元から継承した対象）。無関係な対象は退避する。 */
  setFocus(nodeIds: string[] | null, edgeIds: string[] | null): void {
    this.focusNodes = nodeIds && nodeIds.length ? new Set(nodeIds) : null;
    this.focusEdges = edgeIds && edgeIds.length ? new Set(edgeIds) : null;
    this.applyFocus();
  }

  /** 5D の差分（分岐点以降の差異）を強調する。 */
  setDivergence(nodeIds: string[], edgeIds: string[]): void {
    this.divergedNodes = new Set(nodeIds);
    this.divergedEdges = new Set(edgeIds);
    this.applyAccent();
  }

  /** カメラをノードに合わせる。 */
  focusNode(nodeId: string): void {
    const p = SPATIAL.nodePositions[nodeId];
    if (!p) return;
    this.cam.target.set(p[0], p[1], -p[2]);
    this.cam.dist = 34;
  }

  focusEdge(edgeId: string): void {
    const e = MODEL.edges.find((x) => x.id === edgeId);
    if (!e) return;
    const s = SPATIAL.nodePositions[e.sourceId];
    const t = SPATIAL.nodePositions[e.targetId];
    if (!s || !t) return;
    this.cam.target.set((s[0] + t[0]) / 2, (s[1] + t[1]) / 2, -(s[2] + t[2]) / 2);
    this.cam.dist = 40;
  }

  /** 視点をリセットする。 */
  resetCamera(): void {
    this.cam.yaw = -Math.PI / 2;
    this.cam.pitch = 0.52;
    this.cam.dist = 96;
    this.cam.target.set(4, 6, 0);
  }

  setView(view: string): void {
    switch (view) {
      case 'Overview': this.resetCamera(); break;
      case 'BirdEye': this.cam.yaw = -Math.PI / 2 + 0.5; this.cam.pitch = 1.15; this.cam.dist = 120; break;
      case 'ExplodedFloor': this.cam.dist = 120; break;
      case 'RoomCutaway': this.cam.dist = 42; this.cam.pitch = 0.3; break;
      case 'Security': this.highlightDomain('Security'); break;
      case 'Data': this.highlightDomain('Data'); break;
      case 'Operations': this.highlightDomain('Operations'); break;
      case 'Dependency': this.highlightDomain('Infrastructure'); break;
      default: this.cam.dist = 88; break;
    }
  }

  private highlightDomain(d: string): void {
    for (const [id, mesh] of this.nodeMeshes) {
      const n = MODEL.nodes.find((x) => x.id === id)!;
      const mat = mesh.material as THREE.MeshStandardMaterial;
      mat.opacity = n.domainId === d ? 1 : 0.25;
      mat.transparent = n.domainId !== d;
    }
  }

  /* ---------------- 視覚の適用 ---------------- */
  private applyRingStates(): void {
    for (const [id, ring] of this.ringMeshes) {
      const st = this.ringStates.get(id);
      ring.visible = !!st;
      if (st) (ring.material as THREE.MeshBasicMaterial).color.setHex(RING_COLOR_HEX[st] ?? 0x81909f);
    }
  }

  private applyFocus(): void {
    const has = !!this.focusNodes;
    // 実際に淡い退避状態になっているノードを保持する。UI の data-dimmed は
    // 「フォーカス集合が渡されたか」ではなく「退避が実際に適用されたか」を表す。
    this.dimmedNodeIds.clear();
    for (const [id, mesh] of this.nodeMeshes) {
      const mat = mesh.material as THREE.MeshStandardMaterial;
      const on = !has || this.focusNodes!.has(id);
      if (!on) this.dimmedNodeIds.add(id);
      mat.transparent = !on;
      mat.opacity = on ? 1 : 0.16;
      mat.emissive = new THREE.Color(on && has ? 0x0d2b2a : 0x000000);
    }
    for (const [id, line] of this.edgeLines) {
      const mat = line.material as THREE.LineBasicMaterial;
      const on = !has || !this.focusEdges || this.focusEdges.has(id) || this.focusNodes!.has(id);
      mat.opacity = on ? 0.95 : 0.08;
    }
  }

  private applyAccent(): void {
    for (const [id, line] of this.edgeLines) {
      const mat = line.material as THREE.LineBasicMaterial;
      if (this.divergedEdges.has(id)) {
        mat.color.setHex(0xf08886);
        mat.opacity = 1;
      } else if (this.accentEdges.has(id)) {
        mat.color.setHex(0x5ac7c3);
        mat.opacity = 1;
      } else {
        mat.color.setHex(0x40536a);
        mat.opacity = 0.85;
      }
    }
    for (const [id, mesh] of this.nodeMeshes) {
      const mat = mesh.material as THREE.MeshStandardMaterial;
      if (this.divergedNodes.has(id)) {
        mat.emissive = new THREE.Color(0x4a1512);
      } else if (this.accentNodes.has(id)) {
        mat.emissive = new THREE.Color(0x0d2b2a);
      }
    }
  }

  /* ---------------- 入力 / ループ ---------------- */
  private bindControls(): void {
    const el = this.renderer!.domElement;
    let lastX = 0, lastY = 0, mode: 'orbit' | 'pan' = 'orbit';
    el.addEventListener('pointerdown', (e) => {
      lastX = e.clientX; lastY = e.clientY;
      mode = e.shiftKey || e.button === 1 ? 'pan' : 'orbit';
      // ポインタキャプチャは best-effort の拡張。無効な pointerId では
      // InvalidStateError になるため、握り潰して Fatal にしない。
      try { el.setPointerCapture(e.pointerId); } catch { /* 捕捉は任意 */ }
    });
    el.addEventListener('pointermove', (e) => {
      const dx = e.clientX - lastX, dy = e.clientY - lastY;
      lastX = e.clientX; lastY = e.clientY;
      if (mode === 'orbit') {
        this.cam.yaw -= dx * 0.006;
        this.cam.pitch = Math.max(-1.35, Math.min(1.35, this.cam.pitch + dy * 0.005));
      } else {
        const right = new THREE.Vector3(Math.cos(this.cam.yaw), 0, -Math.sin(this.cam.yaw));
        const fwd = new THREE.Vector3(Math.sin(this.cam.yaw), 0, Math.cos(this.cam.yaw));
        this.cam.target.addScaledVector(right, -dx * 0.06);
        this.cam.target.addScaledVector(fwd, -dy * 0.06);
      }
    });
    el.addEventListener('pointerup', (e) => {
      try { this.renderer!.domElement.releasePointerCapture(e.pointerId); } catch { /* 既に解放済み */ }
    });
    el.addEventListener('wheel', (e) => {
      e.preventDefault();
      this.cam.dist = Math.max(18, Math.min(320, this.cam.dist * (e.deltaY > 0 ? 1.1 : 1 / 1.1)));
    }, { passive: false });

    // ピッキング（Node / Edge / Port / Room を独立して選択）
    const ray = new THREE.Raycaster();
    const ndc = new THREE.Vector2();
    el.addEventListener('click', (e) => {
      const r = el.getBoundingClientRect();
      ndc.x = ((e.clientX - r.left) / r.width) * 2 - 1;
      ndc.y = -((e.clientY - r.top) / r.height) * 2 + 1;
      ray.setFromCamera(ndc, this.camera);
      const hits = ray.intersectObjects(
        [...this.nodeMeshes.values(), ...this.portMeshes.values(), ...this.roomMeshes.values(), ...this.edgeLines.values()],
        true,
      );
      if (!hits.length) return;
      const ud = hits[0].object.userData as { kind: string; id: string };
      this.onPick?.(ud.kind, ud.id);
    });
  }

  /** 描画済みノード数（UI からの参照用）。 */
  get nodeCount(): number { return this.nodeMeshes.size; }

  /** 選択コールバック（ホスト側が store へ反映する） */
  onPick: ((kind: string, id: string) => void) | null = null;

  private resize(): void {
    if (!this.renderer) return;
    const w = this.container.clientWidth || 1;
    const hgt = this.container.clientHeight || 1;
    this.renderer.setSize(w, hgt, false);
    this.camera.aspect = w / hgt;
    this.camera.updateProjectionMatrix();
  }

  private loop = (): void => {
    if (this.destroyed) return;
    this.raf = requestAnimationFrame(this.loop);
    const cp = Math.cos(this.cam.pitch), sp = Math.sin(this.cam.pitch);
    this.camera.position.set(
      this.cam.target.x + Math.cos(this.cam.yaw) * cp * this.cam.dist,
      this.cam.target.y + sp * this.cam.dist,
      this.cam.target.z + Math.sin(this.cam.yaw) * cp * this.cam.dist,
    );
    this.camera.lookAt(this.cam.target);
    this.clock += 0.016;

    // running 状態の辺は脈動させる（Trace に 1 件のイベントがあるときだけ光る）
    if (this.opts.traceDriven && this.traceIndex >= 0) {
      const ev = this.trace[this.traceIndex];
      if (ev?.nextState === 'Running' || ev?.previousState === 'Running') {
        const pulse = 0.6 + 0.4 * Math.sin(this.clock * 6);
        for (const id of this.accentEdges) {
          const line = this.edgeLines.get(id);
          if (line) (line.material as THREE.LineBasicMaterial).opacity = pulse;
        }
      }
    }

    this.renderer!.render(this.scene, this.camera);
    this.updateLabels();
  };

  private updateLabels(): void {
    const w = this.container.clientWidth, hgt = this.container.clientHeight;
    const lod = this.cam.dist > 120 ? 'far' : this.cam.dist > 60 ? 'mid' : 'near';
    const projected = new THREE.Vector3();
    for (const [id, mesh] of this.nodeMeshes) {
      let el = this.labelEls.get(id);
      if (!el) {
        const n = MODEL.nodes.find((x) => x.id === id)!;
        el = h('div', {
          style: 'position:absolute;transform:translate(-50%,-100%);background:rgba(11,18,32,.82);border:1px solid #40536A;border-radius:6px;padding:1px 6px;font-size:11px;white-space:nowrap;pointer-events:auto;cursor:pointer',
          title: `${n.name} (${n.id}) — ${KIND_LABEL[n.kind] ?? n.kind}`,
          onclick: () => this.onPick?.('node', id),
        }, n.name);
        this.labelLayer.append(el);
        this.labelEls.set(id, el);
      }
      projected.copy(mesh.position).project(this.camera);
      if (projected.z > 1) { el.style.display = 'none'; continue; }
      const x = (projected.x * 0.5 + 0.5) * w;
      const y = (-projected.y * 0.5 + 0.5) * hgt;
      el.style.display = '';
      el.style.left = `${x}px`;
      el.style.top = `${y - 22}px`;
      // カメラ向き・遮蔽回避・LOD（遠いほど短縮）。文字は HTML なので**倒置しない**。
      const n = MODEL.nodes.find((x2) => x2.id === id)!;
      el.textContent = lod === 'near' ? n.name : (n.name.length > 14 ? n.name.slice(0, 12) + '…' : n.name);
      el.style.opacity = lod === 'far' ? '0.65' : '1';
      const dimmed = this.dimmedNodeIds.has(id);
      // 退避（focus retreat）の状態を DOM に露出する（E2E が観測できるようにする）。
      el.setAttribute('data-dimmed', String(dimmed));
      el.setAttribute('data-focused', String(!!this.focusNodes && this.focusNodes.has(id)));
      el.style.opacity = dimmed ? '0.25' : el.style.opacity;
    }
  }

  /* ---------------- フォールバック / 破棄 ---------------- */
  private renderDegraded(): void {
    const box = h('div', {
      class: 'degraded-banner',
      style: 'position:absolute;inset:0;display:flex;align-items:center;justify-content:center;background:rgba(11,18,32,.9);color:#F0BA63;font-size:13px;text-align:center;padding:16px;z-index:4',
    }, 'DEGRADED: WebGL が利用できないため、3D シーンを 2D フォールバック（インタラクティブなノード/エッジ一覧）に切り替えます。CSS 透视や画像で 3D を偽装することはありません。');
    this.container.append(box);
    const panel = h('div', { class: 'panel', style: 'margin:12px;overflow:auto;max-height:70%' });
    panel.append(h('h3', { text: '2D フォールバック（インタラクティブ）' }));
    for (const n of MODEL.nodes) {
      panel.append(h('button', {
        class: 'list-row', onclick: () => this.onPick?.('node', n.id),
      }, [
        h('span', { class: 'dot', style: `background:${DOMAIN_COLOR[n.domainId]}` }),
        h('span', { class: 'grow', text: n.name }),
        h('span', { class: 'mono', text: n.id }),
      ]));
    }
    this.container.append(panel);
  }

  destroy(): void {
    this.destroyed = true;
    cancelAnimationFrame(this.raf);
    this.ro?.disconnect();
    this.renderer?.dispose();
    clear(this.container);
  }
}

/* ---------- 宝石形状（v10 spatial_visual_standard.gemstone_roles） ---------- */
function shieldGeometry(): THREE.BufferGeometry {
  const s = new THREE.Shape();
  s.moveTo(-1.5, 1.8); s.lineTo(1.5, 1.8); s.lineTo(1.5, -0.2);
  s.quadraticCurveTo(1.5, -1.6, 0, -2.1);
  s.quadraticCurveTo(-1.5, -1.6, -1.5, -0.2);
  s.closePath();
  return new THREE.ExtrudeGeometry(s, { depth: 0.5, bevelEnabled: true, bevelSize: 0.12, bevelThickness: 0.12, bevelSegments: 1 });
}

function crownGeometry(): THREE.BufferGeometry {
  const s = new THREE.Shape();
  s.moveTo(0, 2.2);
  for (let i = 0; i < 5; i++) {
    const a = (i / 5) * Math.PI * 2 - Math.PI / 2;
    s.lineTo(Math.cos(a) * 2.0, Math.sin(a) * 2.0);
    const a2 = a + Math.PI / 5;
    s.lineTo(Math.cos(a2) * 1.05, Math.sin(a2) * 1.05);
  }
  s.closePath();
  return new THREE.ExtrudeGeometry(s, { depth: 0.6, bevelEnabled: true, bevelSize: 0.1, bevelThickness: 0.1, bevelSegments: 1 });
}

/* ---------- 3D 単独ビュー（3D 次元タブ用） ---------- */
export function mountScene3D(root: HTMLElement): () => void {
  clear(root);
  const wrap = h('div', { class: 'view3d-wrap' });
  const canvasHost = h('div', { class: 'view3d-canvas' });
  const overlay = h('div', { class: 'view3d-overlay' });
  const gizmo = h('div', { class: 'axis-gizmo' });
  canvasHost.append(overlay, gizmo);
  wrap.append(canvasHost);
  root.append(wrap);

  const controls = h('div', { class: 'stage-toolbar' });
  const viewSelect = h('select', { 'aria-label': '3D ビュー' }) as HTMLSelectElement;
  for (const v of ['Overview', 'BirdEye', 'ExplodedFloor', 'RoomCutaway', 'Logical', 'Development', 'Deployment', 'Data', 'Process', 'Security', 'Operations', 'Dependency']) {
    viewSelect.append(h('option', { value: v, text: v }));
  }
  controls.append(
    h('span', { class: 'tool-label', text: 'View' }), viewSelect,
    h('button', { class: 'tool', text: 'Reset Camera', onclick: () => scene?.resetCamera() }),
    h('button', { class: 'tool', text: '選択にフォーカス', onclick: () => focusSel() }),
    h('span', { class: 'tool-label', text: 'ドラッグ: 回転 / Shift+ドラッグ: 平行移動 / ホイール: ズーム' }),
  );
  root.insertBefore(controls, wrap);

  let scene: Scene3D | null = null;
  const ok = true;
  scene = new Scene3D(canvasHost, { view: 'Overview' });
  const mounted = scene.mount();
  scene.onPick = (kind, id) => {
    if (kind === 'node') store.select({ kind: 'node', id });
    else if (kind === 'edge') store.select({ kind: 'edge', id });
    else if (kind === 'port') store.select({ kind: 'port', id });
  };
  viewSelect.addEventListener('change', () => scene?.setView(viewSelect.value));
  if (!mounted) {
    overlay.append(h('div', { class: 'row' }, [h('span', { text: 'WebGL' }), h('span', { text: 'DEGRADED' })]));
  }
  void ok;

  const unsub = store.subscribe((s) => {
    clear(overlay);
    overlay.append(
      h('div', { class: 'row' }, [h('span', { text: 'View' }), h('span', { text: s.view3d })]),
      h('div', { class: 'row' }, [h('span', { text: 'Selection' }), h('span', { text: s.selection.kind === 'none' ? '—' : `${s.selection.kind}:${s.selection.id}` })]),
      h('div', { class: 'row' }, [h('span', { text: 'WebGL' }), h('span', { text: mounted ? 'OK (real Three.js)' : 'DEGRADED' })]),
      h('div', { class: 'row' }, [h('span', { text: 'Nodes' }), h('span', { text: String(scene?.nodeCount ?? 0) })]),
    );
    scene?.setRingStates(s.ringStates);
    if (s.focus.nodeIds.length) scene?.setFocus(s.focus.nodeIds, s.focus.edgeIds);
    if (s.selection.kind === 'node') scene?.focusNode(s.selection.id);
  }, 'scene3d');

  const focusSel = () => {
    const sel = store.state.selection;
    if (sel.kind === 'node') scene?.focusNode(sel.id);
    else if (sel.kind === 'edge') scene?.focusEdge(sel.id);
  };

  return () => { unsub(); scene?.destroy(); };
}
