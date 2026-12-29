// Temporary stand-in for plugins/target/src/TargetsPage.tsx (export TargetsPage), to time
// Backstage's DependencyGraph on the same 500-element neighborhood. Needs gen.js beside it.
import { DependencyGraph } from '@backstage/core-components';
// @ts-ignore plain JS
import { generate, neighborhood } from './gen';

const size = Number(new URLSearchParams(window.location.search).get('size') || 500);
const g = neighborhood(generate(), size);
const nodes = g.nodes.map((n: any) => ({ id: n.id }));
const edges = g.edges.map((e: any) => ({ from: e.source, to: e.target }));

export const TargetsPage = () => (
  <div data-testid="graph" style={{ height: 700 }}>
    <DependencyGraph nodes={nodes} edges={edges} showArrowHeads allowFullscreen={false} fit="contain" />
  </div>
);
