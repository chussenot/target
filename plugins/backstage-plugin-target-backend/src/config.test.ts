import { ConfigReader } from '@backstage/config';
import { loadConfigSchema, type ConfigSchema } from '@backstage/config-loader';
import { readTargetConfig } from './config';

const TOKEN = 'service-token-recognizable-value';
const BASE_URL = 'http://target.target.svc:8080';

function read(target: { baseUrl?: string; token?: string }) {
  return readTargetConfig(new ConfigReader({ target }));
}

describe('readTargetConfig', () => {
  it('reads the address and the token', () => {
    expect(read({ baseUrl: `${BASE_URL}/behind/`, token: TOKEN })).toEqual({
      baseUrl: `${BASE_URL}/behind`,
      token: TOKEN,
    });
  });

  it.each([{ baseUrl: BASE_URL }, { token: TOKEN }, {}])(
    'refuses a configuration that lacks one: %j',
    target => {
      expect(() => read(target)).toThrow(/target\.(baseUrl|token)/);
    },
  );

  it.each([
    'target:8080',
    'ftp://target',
    'not an address',
    'http://user:secret@target',
    'http://target?a=1',
    'http://target#a',
  ])('refuses the address %s without repeating it', baseUrl => {
    const attempt = () => read({ baseUrl, token: TOKEN });
    expect(attempt).toThrow(/`target\.baseUrl`/);
    expect(attempt).not.toThrow(baseUrl);
  });

  it.each([`${TOKEN}\n`, `two ${TOKEN}`, `${TOKEN}é`])(
    'refuses a token a header cannot hold without repeating it: %j',
    token => {
      const attempt = () => read({ baseUrl: BASE_URL, token });
      expect(attempt).toThrow(/`target\.token`/);
      expect(attempt).not.toThrow(TOKEN);
    },
  );
});

// The schema as an instance loads it, from `configSchema` of package.json.
describe('config.d.ts', () => {
  const configs = [
    {
      context: 'app-config.yaml',
      data: { target: { baseUrl: BASE_URL, token: TOKEN } },
    },
  ];
  let schema: ConfigSchema;

  beforeAll(async () => {
    schema = await loadConfigSchema({
      dependencies: [],
      packagePaths: [require.resolve('../package.json')],
      excludePackageDependencies: true,
    });
  });

  it('gives the browser neither the address nor the token', () => {
    const [{ data }] = schema.process(configs, { visibility: ['frontend'] });
    expect(data).toEqual({});
  });

  it('marks the token secret, and the token alone', () => {
    const [{ data }] = schema.process(configs, { visibility: ['secret'] });
    expect(data).toEqual({ target: { token: TOKEN } });
  });

  it('refuses a configuration without the token', () => {
    expect(() =>
      schema.process([
        { context: 'app-config.yaml', data: { target: { baseUrl: BASE_URL } } },
      ]),
    ).toThrow(/token/);
  });
});
