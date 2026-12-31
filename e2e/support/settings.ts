import path from 'node:path';

/** The address of the application: `app.baseUrl` of backstage/app-config.yaml. */
export const APP_URL = 'http://localhost:7007';
/** The path of the proxy endpoint the plugin must use, under the address of the application. */
export const PROXY_PATH = '/api/proxy/target/';

function need(name: string): string {
  const value = process.env[name];
  if (!value) {
    throw new Error(
      `${name} is not set: the end-to-end test is run by scripts/e2e.sh (mise run e2e)`,
    );
  }
  return value;
}

const port = Number(need('E2E_TARGET_PORT'));

/** What `scripts/e2e.sh` gives the tests. */
export const settings = {
  /** The temporary directory of the run: data directories, logs. */
  work: need('E2E_WORK'),
  /** The `target` binary. */
  bin: need('E2E_TARGET_BIN'),
  /** The copy of `fixtures/directories/stored` a service reads, compared after the run. */
  proposalsDir: path.join(need('E2E_WORK'), 'stored'),
  /** The port `target serve` listens on, on 127.0.0.1: where the proxy forwards. */
  port,
  /**
   * The TARGET API token of the run, the one the proxy sends. The tests give it to
   * `target serve` and look for it where it must not be. It is never printed: an assertion
   * about it names the place it was found, never the value.
   */
  token: need('E2E_API_TOKEN'),
  /** The address of the service itself, which the browser must never call. */
  serviceUrl: `http://127.0.0.1:${port}`,
};

/** The data directories `scripts/e2e.sh` ingested, by name. */
export type Catalog =
  | 'shared-database'
  | 'shared-database-next'
  | 'generated'
  | 'backstage-catalog'
  | 'workload-hints';

export function dataDir(catalog: Catalog): string {
  return path.join(settings.work, 'data', catalog);
}
