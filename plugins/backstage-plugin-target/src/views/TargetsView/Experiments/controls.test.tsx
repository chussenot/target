import {
  registerMswTestHooks,
  renderInTestApp,
} from '@backstage/frontend-test-utils';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import type { RequestHandler } from 'msw';
import { setupServer } from 'msw/node';
import routeNotFound from '../../../__testUtils__/recorded/problems/route-not-found.json';
import snapshotNotHeld from '../../../__testUtils__/recorded/problems/snapshot-not-held.json';
import unauthorized from '../../../__testUtils__/recorded/problems/unauthorized.json';
import payApi from '../../../__testUtils__/recorded/proposal-rows/proposal-pay-api.json';
import changed from '../../../__testUtils__/recorded/stored-changed/proposals-hub-selector.json';
import changedResults from '../../../__testUtils__/recorded/stored-changed/results-complete.json';
import duplicate from '../../../__testUtils__/recorded/stored-duplicate/proposals-hub-selector.json';
import hubDossier from '../../../__testUtils__/recorded/workload-hints/dossier-hub-selector.json';
import fanInHub from '../../../__testUtils__/recorded/workload-hints/proposal-hub-selector-fan-in-hub.json';
import hubSelector from '../../../__testUtils__/recorded/workload-hints/proposal-hub-selector.json';
import { problem, replay, testApi } from '../../../__testUtils__/api';
import {
  COMPLETE,
  packageRefused,
  storedService,
  storedYaml,
  withoutDirectory,
} from '../../../__testUtils__/stored';
import type { Label } from '../../../api';
import { ExperimentsSection } from './ExperimentsSection';

// Spec topology-visualization, "No control that writes or executes". Every control of the
// section is named here with what it does. A control that is added fails this test until it is
// added to the list, and the list has no place for one that writes, starts or records anything.
type Does =
  | 'copies text'
  | 'downloads a file'
  | 'opens a link'
  | 'selects a label'
  | 'expands a block'
  | 'reads again';

const INCOMPLETE = changed.data.proposals[0].id;
const CONTROLS: Record<string, Does> = {
  'Show the draft for Fan-in hub': 'selects a label',
  'Show the draft for Potential SPOF': 'selects a label',
  'Show the YAML': 'expands a block',
  'Hide the YAML': 'expands a block',
  'Copy the YAML': 'copies text',
  'How to complete a draft, outside this page': 'opens a link',
  [`Show the YAML of ${COMPLETE}`]: 'expands a block',
  [`Hide the YAML of ${COMPLETE}`]: 'expands a block',
  [`Copy the YAML of ${COMPLETE}`]: 'copies text',
  [`Show the YAML of ${INCOMPLETE}`]: 'expands a block',
  [`Hide the YAML of ${INCOMPLETE}`]: 'expands a block',
  [`Copy the YAML of ${INCOMPLETE}`]: 'copies text',
  [`Show the package of ${COMPLETE}`]: 'expands a block',
  [`Hide the package of ${COMPLETE}`]: 'expands a block',
  'Download README.md': 'downloads a file',
  'Download manifests/chaosengine.yaml': 'downloads a file',
  'Download manifests/chaosexperiment-pod-delete.yaml': 'downloads a file',
  'Download package.json': 'downloads a file',
  Retry: 'reads again',
  'Reload on the current snapshot': 'reads again',
};
const FORBIDDEN =
  /\b(apply|applies|run|start|stop|schedule|approve|save|attach|edit|delete|execute|launch|submit)\b/i;

const LINK = 'How to complete a draft, outside this page';
const HUB_CLOSED = ['Show the draft for Fan-in hub', 'Show the YAML', LINK];
const DOWNLOADS = [
  'Download README.md',
  'Download manifests/chaosengine.yaml',
  'Download manifests/chaosexperiment-pod-delete.yaml',
  'Download package.json',
];

/** Anything a user can reach or press: by its element, its role or its place in the tab order. */
const REACHABLE = [
  'a',
  'button',
  'input',
  'select',
  'textarea',
  'summary',
  'form',
  'audio',
  'video',
  'iframe',
  'object',
  '[contenteditable]',
  '[draggable]',
  '[onclick]',
  '[tabindex]:not([tabindex="-1"])',
  ...['button', 'link', 'menuitem', 'tab', 'switch', 'checkbox', 'option', 'textbox'].map(
    role => `[role="${role}"]`,
  ),
].join(', ');

const section = () => screen.getByRole('region', { name: 'Experiments' });
const controls = () =>
  [...section().querySelectorAll(REACHABLE)].map(
    control => control.getAttribute('aria-label') ?? control.textContent ?? '',
  );
const sorted = (names: readonly string[]) => [...names].sort();

const proposalRoute = (draft: unknown = hubSelector) =>
  replay('/proposal', url => {
    if (url.searchParams.get('format') === 'yaml') {
      return new Response(storedYaml, { headers: { 'content-type': 'application/yaml' } });
    }
    return (url.searchParams.get('label') === 'fan-in-hub' ? fanInHub : draft) as object;
  });

type State = {
  name: string;
  handlers: RequestHandler[];
  /** What the user presses, in this order. */
  press?: readonly string[];
  expected: readonly string[];
};

const states: State[] = [
  {
    name: 'a draft and a complete stored proposal, as they open',
    handlers: [proposalRoute(), ...storedService()],
    expected: [
      ...HUB_CLOSED,
      `Show the YAML of ${COMPLETE}`,
      `Show the package of ${COMPLETE}`,
    ],
  },
  {
    name: 'every block expanded',
    handlers: [proposalRoute(), ...storedService()],
    press: [
      'Show the YAML',
      `Show the YAML of ${COMPLETE}`,
      `Show the package of ${COMPLETE}`,
    ],
    expected: [
      'Show the draft for Fan-in hub',
      'Hide the YAML',
      LINK,
      'Copy the YAML',
      `Hide the YAML of ${COMPLETE}`,
      `Copy the YAML of ${COMPLETE}`,
      `Hide the package of ${COMPLETE}`,
      ...DOWNLOADS,
    ],
  },
  {
    name: 'the draft of the other label',
    handlers: [proposalRoute(), withoutDirectory()],
    press: ['Show the draft for Fan-in hub'],
    expected: ['Show the draft for Potential SPOF', 'Show the YAML', LINK],
  },
  {
    name: 'a refused draft and a refused package',
    handlers: [proposalRoute(payApi), ...storedService({ package: packageRefused })],
    press: [`Show the package of ${COMPLETE}`],
    expected: [`Show the YAML of ${COMPLETE}`, `Hide the package of ${COMPLETE}`],
  },
  {
    name: 'an incomplete proposal whose origin changed',
    handlers: [
      proposalRoute(),
      ...storedService({ proposals: changed, results: changedResults }),
    ],
    press: [`Show the YAML of ${INCOMPLETE}`],
    expected: [
      ...HUB_CLOSED,
      `Hide the YAML of ${INCOMPLETE}`,
      `Copy the YAML of ${INCOMPLETE}`,
      LINK,
      `Show the YAML of ${COMPLETE}`,
      `Show the package of ${COMPLETE}`,
    ],
  },
  {
    name: 'files that gave no proposal',
    handlers: [proposalRoute(), ...storedService({ proposals: duplicate })],
    expected: HUB_CLOSED,
  },
  {
    name: 'no proposals directory',
    handlers: [proposalRoute(), withoutDirectory()],
    expected: HUB_CLOSED,
  },
  {
    name: 'a service without the routes',
    handlers: [
      replay('/proposal', () => problem(routeNotFound)),
      replay('/proposals', () => problem(routeNotFound)),
    ],
    expected: [],
  },
  {
    name: 'every request refused',
    handlers: [
      replay('/proposal', () => problem(unauthorized)),
      replay('/proposals', () => problem(unauthorized)),
    ],
    expected: ['Retry', 'Retry'],
  },
  {
    name: 'the package and the results refused',
    handlers: [
      proposalRoute(),
      ...storedService({
        package: () => problem(unauthorized),
        results: () => problem(unauthorized),
      }),
    ],
    press: [`Show the package of ${COMPLETE}`],
    expected: [
      ...HUB_CLOSED,
      `Show the YAML of ${COMPLETE}`,
      `Hide the package of ${COMPLETE}`,
      'Retry',
      'Retry',
    ],
  },
  {
    name: 'a snapshot that is no longer held',
    handlers: [
      proposalRoute(),
      replay('/proposals', () => problem(snapshotNotHeld)),
    ],
    expected: [...HUB_CLOSED, 'Reload on the current snapshot'],
  },
];

const render = () =>
  renderInTestApp(
    <ExperimentsSection
      target="component:default/hub-selector"
      labels={hubDossier.why.map(({ label }) => label as Label)}
      snapshot={hubSelector.snapshot.id}
      onStale={() => {}}
    />,
    { apis: [testApi()] },
  );

/** Presses each, then waits for the section to hold the controls expected and no other. */
async function reach({ press = [], expected }: State) {
  for (const name of press) {
    await userEvent.click(await screen.findByRole('button', { name }));
  }
  await waitFor(() => {
    expect(within(section()).queryAllByText(/^Loading/)).toEqual([]);
    expect(sorted(controls())).toEqual(sorted(expected));
  });
}

describe('No control that writes or executes', () => {
  const server = setupServer();
  registerMswTestHooks(server);
  const methods = new Set<string>();
  beforeEach(() => {
    methods.clear();
    server.events.on('request:start', ({ request }) => methods.add(request.method));
  });
  afterEach(() => server.events.removeAllListeners());

  describe('Controls of the section', () => {
    it.each(states)('$name', async state => {
      server.use(...state.handlers);

      await render();
      await reach(state);

      for (const name of controls()) {
        expect(Object.keys(CONTROLS)).toContain(name);
      }
      expect([...methods]).toEqual(['GET']);
    });

    it('are all of the list, and the list holds no other', () => {
      const met = states.flatMap(({ press = [], expected }) => [...press, ...expected]);
      expect(sorted([...new Set(met)])).toEqual(sorted(Object.keys(CONTROLS)));
      // Without the path of a file, which can name the fault.
      const words = Object.keys(CONTROLS).map(name => name.replace(/^(Download) .*/, '$1'));
      expect(words.filter(name => FORBIDDEN.test(name))).toEqual([]);
    });

    // A control drawn in a state nobody thought of is still a control of the source.
    it('are written in the source as often as here, and nowhere else', () => {
      const written = readdirSync(__dirname)
        .filter(name => name.endsWith('.tsx') && !name.endsWith('.test.tsx'))
        .flatMap(name => {
          const text = readFileSync(join(__dirname, name), 'utf8');
          const found = text.match(
            /<(Button\w*|Link|a|button|input|select|textarea|form|summary|Menu\w*|Switch|Checkbox|TextField|SearchField)\b|\bon(Click|Press|Submit|Change|KeyDown)=/g,
          );
          return found ? [`${name}: ${found.join(' ')}`] : [];
        });
      expect(sorted(written)).toEqual([
        'DraftProposal.tsx: <Button onPress=',
        'DraftYaml.tsx: <Link',
        'LitmusPackage.tsx: <Button onPress= <Button onPress=',
        'YamlToCopy.tsx: <Button onPress= <Button onPress=',
      ]);
    });

    it('do what the list says, and ask by GET alone', async () => {
      const copied = jest.fn().mockResolvedValue(undefined);
      const user = userEvent.setup();
      jest.spyOn(navigator.clipboard, 'writeText').mockImplementation(copied);
      const saved: string[] = [];
      Object.assign(URL, {
        createObjectURL: () => 'blob:test/1',
        revokeObjectURL: () => {},
      });
      jest
        .spyOn(HTMLAnchorElement.prototype, 'click')
        .mockImplementation(function save(this: HTMLAnchorElement) {
          saved.push(this.download);
        });
      const [, expanded] = states;
      server.use(...expanded.handlers);
      await render();
      await reach(expanded);

      // What each did, one at a time: nothing but what its name says.
      const did: Record<string, { copies: number; files: number }> = {};
      const listed = expanded.expected.filter(name =>
        ['copies text', 'downloads a file'].includes(CONTROLS[name]),
      );
      for (const name of listed) {
        const before = { copies: copied.mock.calls.length, files: saved.length };
        await user.click(screen.getByRole('button', { name }));
        did[name] = {
          copies: copied.mock.calls.length - before.copies,
          files: saved.length - before.files,
        };
      }
      expect(did).toEqual(
        Object.fromEntries(
          listed.map(name => [
            name,
            CONTROLS[name] === 'copies text'
              ? { copies: 1, files: 0 }
              : { copies: 0, files: 1 },
          ]),
        ),
      );
      expect(screen.getByRole('link', { name: LINK })).toHaveAttribute('target', '_blank');
      expect(saved).toEqual([
        'README.md',
        'chaosengine.yaml',
        'chaosexperiment-pod-delete.yaml',
        'package.json',
      ]);
      expect([...methods]).toEqual(['GET']);
      jest.restoreAllMocks();
    });
  });
});

// Spec topology-visualization, "Experiment wording in the interface". The static text is
// searched by src/wording.test.ts, over the whole source of the plugin.
describe('Experiment wording in the interface', () => {
  const server = setupServer();
  registerMswTestHooks(server);

  it.each(states)('What TARGET does not do: $name', async state => {
    server.use(...state.handlers);

    await render();
    await reach(state);

    expect(section()).toHaveTextContent(
      'TARGET executes nothing and records no approval: a package is applied and started by a person, elsewhere.',
    );
    // The words of the section. A whole file or document shown in it has its own: the README
    // of a package names the drift a GitOps controller reverts.
    const words = section().cloneNode(true) as HTMLElement;
    words.querySelectorAll('pre').forEach(source => source.remove());
    expect(words.textContent).not.toMatch(
      /\b(proves|proof|confirms|disproves|approved|redundant|alternative path|fallback|drift)\b/i,
    );
    expect(words.textContent).not.toMatch(/(?<!Potential )SPOF/);
  });
});
