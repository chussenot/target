// A stand-in for Cytoscape.js in the component tests: jsdom has no canvas. It keeps what a
// view hands to the library, the elements at creation and the decorations after it, and
// lets a test tap a node as a pointer would. Nothing is laid out or drawn.
import type { ElementDefinition } from 'cytoscape';

type Handler = (event: { target: FakeElement }) => void;

class FakeElement {
  readonly classes = new Set<string>();
  constructor(readonly definition: ElementDefinition) {
    for (const name of String(definition.classes ?? '').split(' ').filter(Boolean)) {
      this.classes.add(name);
    }
  }
  id(): string {
    return String(this.definition.data.id);
  }
  data(name: string): unknown {
    return this.definition.data[name];
  }
  addClass(names: string) {
    names.split(' ').filter(Boolean).forEach(name => this.classes.add(name));
  }
  removeClass(names: string) {
    names.split(' ').forEach(name => this.classes.delete(name));
  }
}

/** One instance a view created. */
export class FakeCore {
  readonly all: FakeElement[];
  destroyed = false;
  #tap: Handler[] = [];

  constructor(readonly options: { elements: ElementDefinition[] }) {
    this.all = options.elements.map(definition => new FakeElement(definition));
  }
  on(_event: string, _selector: string, handler: Handler) {
    this.#tap.push(handler);
  }
  batch(work: () => void) {
    work();
  }
  elements() {
    return this.all;
  }
  destroy() {
    this.destroyed = true;
  }

  /** What a pointer does: a tap on the node with this id. */
  tap(id: string) {
    const target = this.all.find(element => element.id() === id);
    if (!target) {
      throw new Error(`no element ${id} on the canvas`);
    }
    this.#tap.forEach(handler => handler({ target }));
  }
  /** The elements as they were handed over. */
  get definitions(): ElementDefinition[] {
    return this.options.elements;
  }
  nodes(): ElementDefinition[] {
    return this.definitions.filter(e => e.group === 'nodes' && !e.data.box);
  }
  boxes(): ElementDefinition[] {
    return this.definitions.filter(e => e.group === 'nodes' && e.data.box);
  }
  edges(): ElementDefinition[] {
    return this.definitions.filter(e => e.group === 'edges');
  }
  /** The ids of the elements that carry a decoration now. */
  decorated(name: string): string[] {
    return this.all.filter(element => element.classes.has(name)).map(e => e.id());
  }
}

/** Every instance created since the last `reset`, in order. */
export const created: FakeCore[] = [];

/** The instance on the page: the last one created that was not destroyed. */
export function canvas(): FakeCore {
  const live = created.filter(core => !core.destroyed);
  if (live.length === 0) {
    throw new Error('no canvas is drawn');
  }
  return live[live.length - 1];
}

export function reset() {
  created.length = 0;
}

/** What `jest.mock('.../GraphCanvas/cytoscape', () => fakeCytoscapeModule())` gives. */
export function fakeCytoscapeModule() {
  return {
    loadCytoscape: () =>
      Promise.resolve((options: { elements: ElementDefinition[] }) => {
        const core = new FakeCore(options);
        created.push(core);
        return core;
      }),
  };
}
