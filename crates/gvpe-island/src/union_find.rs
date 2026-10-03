//! 并查集（union-find），**crate 私有**。
//!
//! ## 为什么代表元取"最小索引"
//!
//! 标准 union-find 用 union-by-rank / union-by-size 保证摊还近常数时间，但那会
//! 让最终代表元依赖**合并顺序**，island 编号就不可复现了。
//!
//! 本实现改用 **union-by-min**：合并时永远把较大的代表元挂到较小的代表元下。
//! 于是"一个分量的最终代表元 == 该分量内的最小 body 索引"，与边的到达顺序
//! 严格无关 —— 这是 island 编号确定性的机制之一（另一机制是边在合并前先排序，
//! 见 [`crate::Islands`] 模块文档）。
//!
//! 代价：放弃 union-by-rank 的摊还 α 保证，最坏复杂度退化为
//! `O((V + E) · log V)`（路径压缩单独作用的上界）。对 MVP 规模的
//! 每帧 body 集合（百级 ~ 万级）实测远快于该上界；v0.11 若需要更严格的界，
//! 可换成"union-by-size + 分离代表元表（component → min index）"，语义等价。
//!
//! `find` 用**迭代**实现（不用递归），避免长链（星形 / 链式拓扑）下的栈溢出。

/// 并查集：body 索引 `[0, count)` 上的等价关系。
///
/// `mod union_find` 本身是 crate 私有的，故内部项用 `pub` 即可 —— `redundant_pub_crate`
/// 指出 `pub(super)` / `pub(crate)` 在私有模块内属冗余可见性（不会泄漏到 crate 外）。
#[derive(Clone, Debug)]
pub struct UnionFind {
    /// `parent[i]` 为 i 的父指针；根节点满足 `parent[root] == root`。
    parent: Vec<u32>,
}

impl UnionFind {
    /// 构造 `count` 个互不连通的节点。
    pub fn with_count(count: usize) -> Self {
        let mut parent = Vec::with_capacity(count);
        for i in 0..count {
            parent.push(u32::try_from(i).unwrap_or(u32::MAX));
        }
        Self { parent }
    }

    /// 节点数量。
    pub fn len(&self) -> usize {
        self.parent.len()
    }

    /// 查找 `x` 所在分量的代表元（分量最小 body 索引），并做路径压缩。
    ///
    /// # Panics
    ///
    /// `x >= self.len()` 时索引越界 panic —— 调用方（[`crate::Islands`]）保证
    /// 传入索引合法。
    pub fn find(&mut self, x: u32) -> u32 {
        let mut root = x;
        while self.parent[root as usize] != root {
            root = self.parent[root as usize];
        }
        // 路径压缩：把 x → root 路径上的每个节点直连到 root。
        let mut cur = x;
        while self.parent[cur as usize] != root {
            let next = self.parent[cur as usize];
            self.parent[cur as usize] = root;
            cur = next;
        }
        root
    }

    /// 合并 `a` 与 `b` 所在分量（代表元取分量最小索引）。
    ///
    /// # Panics
    ///
    /// `a` / `b` 越界时 panic（见 [`find`](Self::find)）。
    pub fn union(&mut self, a: u32, b: u32) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra == rb {
            return;
        }
        // 代表元归一化：永远把大代表元挂到小代表元下。
        if ra < rb {
            self.parent[rb as usize] = ra;
        } else {
            self.parent[ra as usize] = rb;
        }
    }
}
