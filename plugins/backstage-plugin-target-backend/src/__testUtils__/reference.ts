import { BUDGET } from '../actions/reduction';
import { DEADLINE_MS } from '../actions/registerReadAction';
import { TIMEOUT_MS } from '../client';
import {
  errorOfProblem,
  noAnswerInTime,
  overBudget,
  PROBLEM_CODES,
  requestTooLong,
  tooSlow,
  unreachable,
  unusableAnswer,
} from '../client/errors';
import { acceptedBy, tools } from './tools';

/** One parameter, as the JSON schema an agent reads describes it. */
interface Parameter {
  type: string;
  description: string;
  enum?: string[];
  default?: unknown;
  minimum?: number;
  maximum?: number;
  maxLength?: number;
  minItems?: number;
  maxItems?: number;
  items?: Parameter;
}

const HEAD = ['Parameter', 'Is', 'Default', 'Accepts'];

/** The part of the reference page of the tools that is written from the registered actions. */
export async function referenceOfTheTools(): Promise<string> {
  const { registered, call, client } = tools(() => ({}));

  /** What an action says of a call without parameters: its rule, when none alone is required. */
  async function refusalWithout(name: string): Promise<string> {
    const refusal = await call(name, {}).then(
      () => '',
      (error: Error) => error.message,
    );
    return refusal.match(/Refine the call: (.*\.)/)?.[1] ?? '';
  }

  const described = [];
  for (const { name, title, schema } of await registered()) {
    client.mockClear();
    // The route is the one the action asks. The empty answer of the stand-in can make it fail then.
    await call(name, acceptedBy(name)).catch(() => undefined);
    const [[route]] = client.mock.calls;
    const { properties, required = [] } = schema.input as {
      properties: Record<string, Parameter>;
      required?: string[];
    };
    const rule = required.length > 0 ? '' : await refusalWithout(name);
    const rows = Object.entries(properties).map(([parameter, value]) => [
      `\`${parameter}\``,
      firstSentence(value.description),
      required.includes(parameter) ? 'required' : byDefault(value),
      accepted(value),
    ]);
    described.push({ name, title, route, rule, rows });
  }

  // A parameter that is the same in three tools or more is described once.
  const uses = new Map<string, number>();
  for (const row of described.flatMap(({ rows }) => rows)) {
    uses.set(String(row), (uses.get(String(row)) ?? 0) + 1);
  }
  const isShared = (row: string[]) => uses.get(String(row))! > 2;
  const shared = new Map(
    described
      .flatMap(({ rows }) => rows)
      .filter(isShared)
      .map(row => [String(row), row]),
  );

  return [
    '## The tools',
    '"Is" gives the first sentence of the description an agent reads: the server gives it whole, with the list of the tools.',
    'Shared by most, and named under each tool that takes it:',
    table(HEAD, [...shared.values()]),
    ...described.flatMap(({ name, title, route, rule, rows }) => {
      const own = rows.filter(row => !isShared(row));
      const also = rows.filter(isShared).map(([parameter]) => parameter);
      return [
        `### \`target.${name}\``,
        [
          `${title}. Reads \`GET ${route}\`.`,
          rule,
          also.length > 0 && `Takes ${also.join(' and ')}.`,
        ]
          .filter(Boolean)
          .join(' '),
        ...(own.length > 0 ? [table(HEAD, own)] : []),
      ];
    }),
    '## Errors',
    'In the words the caller reads. `ref` stands for the parameter at fault, `7` for the seconds of `Retry-After`, `62900` for the size, `listLimit` and `5` for the limit.',
    table(['When', 'Error', 'Message'], errors()),
  ].join('\n\n');
}

function errors(): string[][] {
  const rows = new Map<string, { codes: string[]; error: Error }>();
  const add = (when: string, error: Error) => {
    const key = `${error.name} ${error.message}`;
    const row = rows.get(key) ?? { codes: [], error };
    row.codes.push(when);
    rows.set(key, row);
  };
  for (const code of PROBLEM_CODES) {
    add(
      `\`${code}\``,
      errorOfProblem(
        { type: `urn:target:problem:${code}`, parameter: 'ref' },
        '7',
      )!,
    );
  }
  add(
    '`invalid-parameter`, for a component of an excluded type',
    errorOfProblem(
      {
        type: 'urn:target:problem:invalid-parameter',
        parameter: 'ref',
        detail: '`ref`: `component:default/lib` has the excluded type `library`',
      },
      null,
    )!,
  );
  add('values longer than the 16 KiB of a request', requestTooLong());
  add('an answer that is not one of the service', unusableAnswer('example'));
  add(`no whole answer within ${TIMEOUT_MS / 1000} seconds`, noAnswerInTime());
  add(
    `no answer that fits within ${DEADLINE_MS / 1000} seconds, the limit being halved`,
    tooSlow('listLimit', 5),
  );
  add('no connection', unreachable(undefined));
  add(
    'an answer over the budget that nothing shortens',
    overBudget(62_900, BUDGET, '/api/v1/dossier', {
      command: 'target dossier <ref> --format json',
    }),
  );
  return [...rows.values()].map(({ codes, error }) => [
    codes.join(', '),
    `\`${error.name}\``,
    error.message,
  ]);
}

function accepted(parameter: Parameter): string {
  const { items, minItems, maxItems, minimum, maximum, maxLength } = parameter;
  if (items) {
    const count =
      minItems === maxItems ? `${minItems}` : `${minItems} to ${maxItems}`;
    return `${count} of: ${accepted({ ...items, description: parameter.description })}`;
  }
  if (parameter.enum) {
    return parameter.enum.map(value => `\`${value}\``).join(', ');
  }
  if (parameter.type === 'integer') {
    return `${minimum} to ${maximum}`;
  }
  const form = [
    'entity ref',
    'declared dependency edge',
    'id that `list-proposals` gives',
    '64 lower-case hexadecimal characters',
  ].find(words => parameter.description.includes(words));
  return form
    ? {
        'entity ref': '`kind:namespace/name`',
        'declared dependency edge': '`source class target`',
        'id that `list-proposals` gives': 'the id of a proposal',
        '64 lower-case hexadecimal characters':
          '64 lower-case hexadecimal characters',
      }[form]!
    : `text, at most ${maxLength} characters`;
}

function byDefault({ default: value }: Parameter): string {
  return value === undefined ? 'none' : `\`${value}\``;
}

function firstSentence(description: string): string {
  return description.replace(/^(.*?[^.]\.)(\s.*)?$/s, '$1');
}

function table(head: string[], rows: string[][]): string {
  const line = (cells: string[]) =>
    `| ${cells.map(cell => cell.replaceAll('|', '\\|')).join(' | ')} |`;
  return [line(head), `|${head.map(() => '---|').join('')}`, ...rows.map(line)].join(
    '\n',
  );
}
