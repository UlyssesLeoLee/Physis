// unsafe 清单一致性校验器。
//
// 为什么需要它：docs/04_detailed_design/62_unsafe_inventory.md 是 unsafe 构造的
// 权威登记，发布清单 §1.2 要求「unsafe 块总数 < 30，且每次新增都在该文件登记」。
// 但「登记」若是纯人工约定，就只能靠 review 记得 —— 2026-12-20 的实测就发现
// 该文件登记了**已不存在**的 unsafe（gvpe-vector 整个 crate 未落地、
// Pool::get_unchecked / Slab::get_unchecked 已无 unsafe），
// 而**真实存在的 unsafe 块一个都没登记**。
//
// 本脚本把这条约定变成可执行门禁：
//
//   1. 按与人工统计同一套口径枚举 workspace 成员里 crates 目录下 src 子树里的
//      unsafe 构造（排除 tests.rs 与 tests 目录 —— 测试里的 unsafe 不计入产品代码）；
//   2. 与清单文件里登记的实测值比对，不一致即 exit 1 并打印差值；
//   3. 额外检查 SAFETY 注释覆盖：每个 unsafe 块 / fn / impl 的上文 8 行内
//      必须有 SAFETY 注释（57_coding_standards.md §5 的硬性要求）。
//
// 用法：node tools/check-unsafe-inventory.mjs [--repo <path>]
// 退出码：0 = 一致；1 = 不一致（漏登记 / 多登记 / SAFETY 注释缺失）。

import { readFileSync, readdirSync, statSync } from "node:fs";
import { join, relative, sep } from "node:path";

const argv = process.argv.slice(2);
let repoRoot = process.cwd();
for (let i = 0; i < argv.length; i += 1) {
  if (argv[i] === "--repo" && argv[i + 1]) {
    repoRoot = argv[i + 1];
    i += 1;
  }
}

const INVENTORY = join(
  repoRoot,
  "docs",
  "04_detailed_design",
  "62_unsafe_inventory.md",
);

const UNSAFE_BLOCK = /\bunsafe\s*\{/g;
const UNSAFE_FN = /\bunsafe\s+(extern\s+"[^"]*"\s+)?fn\b/g;
const UNSAFE_IMPL = /\bunsafe\s+impl\b/g;
const UNSAFE_TRAIT = /\bunsafe\s+trait\b/g;

/** 去掉注释但保留行号（Rust 块注释可嵌套，故用计数法）。 */
function stripComments(src) {
  let out = "";
  let i = 0;
  let depth = 0;
  let inString = false;
  let inChar = false;
  while (i < src.length) {
    const c = src[i];
    const next = src[i + 1];
    if (depth > 0) {
      if (c === "/" && next === "*") {
        depth += 1;
        i += 2;
        continue;
      }
      if (c === "*" && next === "/") {
        depth -= 1;
        i += 2;
        continue;
      }
      out += c === "\n" ? "\n" : " ";
      i += 1;
      continue;
    }
    if (inString) {
      out += c;
      if (c === "\\") {
        out += next ?? "";
        i += 2;
        continue;
      }
      if (c === '"') inString = false;
      i += 1;
      continue;
    }
    if (inChar) {
      out += c;
      if (c === "\\") {
        out += next ?? "";
        i += 2;
        continue;
      }
      if (c === "'") inChar = false;
      i += 1;
      continue;
    }
    if (c === "/" && next === "/") {
      while (i < src.length && src[i] !== "\n") {
        out += " ";
        i += 1;
      }
      continue;
    }
    if (c === "/" && next === "*") {
      depth = 1;
      i += 2;
      continue;
    }
    if (c === '"') {
      inString = true;
      out += c;
      i += 1;
      continue;
    }
    if (c === "'" && src[i + 2] !== undefined) {
      // 区分字符字面量与生命周期标注：'a 后紧跟非引号即生命周期，跳过。
      const lifetime = /^'[A-Za-z_][A-Za-z0-9_]*[^']/.test(src.slice(i));
      if (!lifetime) {
        inChar = true;
        out += c;
        i += 1;
        continue;
      }
    }
    out += c;
    i += 1;
  }
  return out;
}

function walk(dir, out) {
  let entries;
  try {
    entries = readdirSync(dir, { withFileTypes: true });
  } catch {
    return out;
  }
  for (const entry of entries.sort((a, b) => a.name.localeCompare(b.name))) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) {
      walk(full, out);
    } else if (entry.isFile() && entry.name.endsWith(".rs")) {
      out.push(full);
    }
  }
  return out;
}

/** workspace 成员里位于 crates 目录下的 crate（与 ci.yml 的 AC-02 派生规则同源）。 */
function workspaceCrates() {
  const toml = readFileSync(join(repoRoot, "Cargo.toml"), "utf8");
  const block = toml.match(/\[workspace\]([\s\S]*?)\n\]/);
  if (!block) return [];
  const members = [...block[1].matchAll(/"crates\/([a-z0-9_-]+)"/g)].map((m) => m[1]);
  return members.filter((c) => {
    try {
      return statSync(join(repoRoot, "crates", c, "Cargo.toml")).isFile();
    } catch {
      return false;
    }
  });
}

const counts = { blocks: 0, fns: 0, impls: 0, traits: 0 };
const byCrate = new Map();
const sites = [];
const missingSafety = [];

function record(crate, kind, file, line) {
  counts[kind === "block" ? "blocks" : kind === "fn" ? "fns" : kind === "impl" ? "impls" : "traits"] += 1;
  byCrate.set(crate, (byCrate.get(crate) ?? 0) + 1);
  sites.push({ crate, kind, file, line });
}

for (const crate of workspaceCrates()) {
  const srcDir = join(repoRoot, "crates", crate, "src");
  const files = walk(srcDir, []).filter((f) => {
    const rel = relative(srcDir, f);
    return !rel.split(sep).includes("tests") && !f.endsWith("tests.rs");
  });
  for (const file of files) {
    const raw = readFileSync(file, "utf8");
    const code = stripComments(raw);
    const codeLines = code.split(/\r?\n/);
    const rawLines = raw.split(/\r?\n/);
    const rel = relative(repoRoot, file).split(sep).join("/");
    const seen = new Set();

    const scan = (regex, kind) => {
      regex.lastIndex = 0;
      let m;
      while ((m = regex.exec(code)) !== null) {
        const line = code.slice(0, m.index).split("\n").length; // 1-based
        const key = `${kind}:${line}`;
        if (seen.has(key)) continue;
        seen.add(key);
        record(crate, kind, rel, line);
        // SAFETY 覆盖判定:
        //   - `unsafe { }` / `unsafe impl` —— clippy 的 `undocumented_unsafe_blocks`
        //     要求**紧邻上一行**有含 `SAFETY:` 的注释;这里放宽到 8 行窗口。
        //   - `unsafe fn` —— Rust 惯例是写 `# Safety` 文档节(clippy 的
        //     `missing_safety_doc` 查的就是它),不是行内 `SAFETY:` 注释。
        //     因此对 `fn` 额外接受上文 30 行内的 `# Safety` 标题。
        const isFn = kind === "fn";
        const from = Math.max(0, line - (isFn ? 30 : 9));
        const window = rawLines.slice(from, line).join("\n");
        const hasSafety =
          /SAFETY\s*:/.test(window) || (isFn && /#\s*Safety/.test(window));
        if (!hasSafety) {
          missingSafety.push(`${kind.padEnd(5)} ${rel}:${line}`);
        }
      }
    };

    scan(UNSAFE_BLOCK, "block");
    scan(UNSAFE_FN, "fn");
    scan(UNSAFE_IMPL, "impl");
    scan(UNSAFE_TRAIT, "trait");
    void codeLines;
  }
}

// ---- 与清单文件登记的实测值比对 ----
const inventoryText = readFileSync(INVENTORY, "utf8");
const m = inventoryText.match(
  /<!-- unsafe-inventory-baseline[\s\S]*?unsafe_blocks=(\d+)[\s\S]*?unsafe_fns=(\d+)[\s\S]*?unsafe_impls=(\d+)[\s\S]*?-->/,
);

const expected = m
  ? { blocks: Number(m[1]), fns: Number(m[2]), impls: Number(m[3]) }
  : null;

console.log("=== unsafe 清单一致性校验 ===");
console.log(`仓库: ${repoRoot}`);
console.log(
  `实测: 块 ${counts.blocks} / unsafe fn ${counts.fns} / unsafe impl ${counts.impls}` +
    (counts.traits ? ` / unsafe trait ${counts.traits}` : ""),
);
console.log(
  expected
    ? `登记: 块 ${expected.blocks} / unsafe fn ${expected.fns} / unsafe impl ${expected.impls}`
    : "登记: ✗ 清单文件里找不到 unsafe-inventory-baseline 实测基线块",
);
console.log("按 crate 分布:");
for (const [crate, n] of [...byCrate.entries()].sort((a, b) => b[1] - a[1])) {
  console.log(`  ${crate.padEnd(16)} ${n}`);
}
console.log("按文件分布（登记口径 = 文件 + 数量 + 不变式分类，行号会随注释插入漂移，故不登记行号）:");
const byFile = new Map();
for (const s of sites) {
  const key = `${s.file} [${s.kind}]`;
  byFile.set(key, (byFile.get(key) ?? 0) + 1);
}
for (const [key, n] of [...byFile.entries()].sort((a, b) => a[0].localeCompare(b[0]))) {
  console.log(`  ${key.padEnd(46)} ${n}`);
}

let failed = false;
if (!expected) {
  failed = true;
  console.error("✗ 清单文件里找不到 unsafe-inventory-baseline 实测基线块，无法校验。");
}
for (const key of expected ? ["blocks", "fns", "impls"] : []) {
  if (counts[key] !== expected[key]) {
    failed = true;
    console.error(
      `✗ ${key}: 实测 ${counts[key]} ≠ 登记 ${expected[key]}（差 ${counts[key] - expected[key]}）`,
    );
  }
}

if (missingSafety.length > 0) {
  failed = true;
  console.error(`✗ ${missingSafety.length} 处 unsafe 缺 SAFETY 注释:`);
  for (const s of missingSafety) console.error(`    ${s}`);
}

if (failed) {
  console.error("");
  console.error(
    "处置：① 把新增/删除的 unsafe 逐条登记进 62_unsafe_inventory.md（含位置与不变式）；",
  );
  console.error(
    "      ② 同步更新该文件的 unsafe-inventory-baseline 实测基线块；",
  );
  console.error("      ③ 补齐缺失的 SAFETY 注释（57_coding_standards.md §5）。");
  process.exit(1);
}

console.log("✓ 与清单登记一致，且每个 unsafe 都有 SAFETY 注释。");
process.exit(0);
