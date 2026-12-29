// Runs inside the page. window.run(scenario) returns timings in milliseconds.
import cytoscape from 'cytoscape';
import dagre from 'cytoscape-dagre';
import elk from 'cytoscape-elk';
import Graph from 'graphology';
import Sigma from 'sigma';
import { generate, neighborhood } from './gen.js';
cytoscape.use(dagre); cytoscape.use(elk);

const raf = () => new Promise(r => requestAnimationFrame(r));
const settle = async () => { await raf(); await raf(); };
const median = a => [...a].sort((x, y) => x - y)[a.length >> 1];
const COLOR = { component: '#36b', api: '#2a7', resource: '#c63' };

async function frames(step, n = 30) {
  await settle();
  const d = []; let last = await raf(); const t0 = performance.now();
  for (let i = 0; i < n; i++) {
    step(i); const t = await raf(); d.push(t - last); last = t;
    if (performance.now() - t0 > 30000) break;
  }
  return { median: median(d), max: Math.max(...d), n: d.length };
}

window.run = async ({ lib, size, layout = 'preset', compound = false }) => {
  const full = generate();
  const g = size === 'all' ? full : neighborhood(full, size);
  const el = document.getElementById('c');
  const out = { nodes: g.nodes.length, edges: g.edges.length };
  if (lib === 'sigma') {
    const t0 = performance.now();
    const gr = new Graph({ type: 'directed', multi: false });
    for (const n of g.nodes) gr.addNode(n.id, { x: n.x, y: -n.y, size: 3, color: COLOR[n.kind], label: n.id });
    for (const e of g.edges) gr.addDirectedEdge(e.source, e.target, { type: 'arrow', size: 1, color: '#bbb' });
    const s = new Sigma(gr, el);
    await settle(); out.render = performance.now() - t0;
    const cam = s.getCamera();
    out.pan = await frames(i => cam.setState({ x: 0.5 + (i % 10) * 0.01 }));
    out.zoom = await frames(i => cam.setState({ ratio: 1 - (i % 10) * 0.04 }));
    await settle(); const t2 = performance.now();
    g.edges.slice(0, 20).forEach(e => gr.setEdgeAttribute(e.source, e.target, 'color', '#d00'));
    await settle(); out.highlight = performance.now() - t2;
    return out;
  }
  const parents = compound ? [...new Set(g.nodes.map(n => n.system))].map(id => ({ data: { id } })) : [];
  out.parents = parents.length;
  const t0 = performance.now();
  const cy = cytoscape({
    container: el,
    renderer: { name: 'canvas', webgl: lib === 'cy-webgl' },
    elements: { nodes: parents.concat(g.nodes.map(n => ({ data: { id: n.id, kind: n.kind, ...(compound && { parent: n.system }) }, position: { x: n.x, y: n.y } }))),
      edges: g.edges.map(e => ({ data: e })) },
    layout: { name: 'preset', fit: true },
    style: [
      { selector: 'node', style: { width: 10, height: 10, label: 'data(id)', 'font-size': 6, 'background-color': '#36b', 'min-zoomed-font-size': 8 } },
      { selector: 'node[kind="api"]', style: { 'background-color': '#2a7' } },
      { selector: 'node[kind="resource"]', style: { 'background-color': '#c63' } },
      { selector: ':parent', style: { 'background-color': '#eee', 'background-opacity': 0.5 } },
      // bezier is what arrows need in canvas mode; haystack would hide direction
      { selector: 'edge', style: { width: 1, 'curve-style': 'bezier', 'target-arrow-shape': 'triangle', 'line-color': '#bbb', 'target-arrow-color': '#bbb' } },
    ],
  });
  await settle(); out.render = performance.now() - t0;
  if (layout !== 'preset') {
    const t1 = performance.now();
    const opts = layout === 'dagre' ? { name: 'dagre', rankDir: 'TB' }
      : { name: 'elk', elk: { algorithm: 'layered', 'elk.direction': 'DOWN', 'elk.hierarchyHandling': 'INCLUDE_CHILDREN' } };
    const l = cy.layout({ ...opts, animate: false, fit: true });
    const done = l.promiseOn('layoutstop'); l.run(); await done; await settle();
    out.layout = performance.now() - t1;
  }
  const z = cy.zoom();
  let renders = 0; cy.on('render', () => renders++);
  out.pan = await frames(i => cy.panBy({ x: i % 20 < 10 ? 8 : -8, y: 0 }));
  out.zoom = await frames(i => cy.zoom({ level: z * (1 + (i % 10) * 0.05), renderedPosition: { x: 640, y: 400 } }));
  out.redraws = renders; // redraws seen over the pan and zoom steps (60 requested)
  await settle(); const t2 = performance.now();
  cy.edges().slice(0, 20).style({ 'line-color': '#d00', width: 3 }); // path highlighting
  await settle(); out.highlight = performance.now() - t2;
  return out;
};
