// Seeded synthetic catalog graph: 10k nodes, 40k edges, grouped in systems.
// Positions are precomputed so that renderers are compared without a layout.
export function generate(seed = 42, N = 10000, E = 40000, S = 200) {
  let a = seed >>> 0;
  const rnd = () => { a = (a + 0x6d2b79f5) >>> 0; let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
  const nodes = [], edges = [], seen = new Set();
  const cols = Math.ceil(Math.sqrt(S)), per = Math.ceil(N / S), side = Math.ceil(Math.sqrt(per));
  for (let i = 0; i < N; i++) {
    const s = i % S, k = Math.floor(i / S), r = rnd();
    nodes.push({ id: 'n' + i, system: 's' + s, kind: r < 0.6 ? 'component' : r < 0.85 ? 'api' : 'resource',
      x: (s % cols) * side * 40 + (k % side) * 30, y: Math.floor(s / cols) * side * 40 + Math.floor(k / side) * 30 });
  }
  while (edges.length < E) {
    const u = Math.floor(rnd() * N), p = rnd();
    let v = p < 0.6 ? (u % S) + S * Math.floor(rnd() * per)     // same system
      : p < 0.8 ? Math.floor(rnd() ** 4 * N)                    // skewed: hubs
      : Math.floor(rnd() * N);
    if (v >= N || v === u || seen.has(u + ':' + v)) continue;
    seen.add(u + ':' + v);
    edges.push({ id: 'e' + edges.length, source: 'n' + u, target: 'n' + v });
  }
  return { nodes, edges };
}

// BFS from the highest-degree node, both directions, until nodes + edges reach `size`.
export function neighborhood(g, size = 500) {
  const adj = new Map(g.nodes.map(n => [n.id, []]));
  for (const e of g.edges) { adj.get(e.source).push(e.target); adj.get(e.target).push(e.source); }
  let root = g.nodes[0].id;
  for (const [id, l] of adj) if (l.length > adj.get(root).length) root = id;
  const ids = new Set([root]), queue = [root];
  let induced = 0;
  while (queue.length && ids.size + induced < size)
    for (const w of adj.get(queue.shift())) if (!ids.has(w) && ids.size + induced < size) {
      induced += adj.get(w).filter(x => ids.has(x)).length;
      ids.add(w); queue.push(w);
    }
  const picked = g.edges.filter(e => ids.has(e.source) && ids.has(e.target)).slice(0, size - ids.size);
  return { nodes: g.nodes.filter(n => ids.has(n.id)), edges: picked };
}
