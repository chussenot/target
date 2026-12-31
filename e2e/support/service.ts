import { spawn, type ChildProcess } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { dataDir, settings, type Catalog } from './settings';

/**
 * How `target serve` is run: on which data directory, with which token, and on which
 * proposals directory if any.
 */
export type Serving = {
  catalog: Catalog;
  /** The token the service asks for. Absent: the one the proxy sends. */
  token?: string;
  /** Absent: the service reads no proposals directory and allows no environment. */
  proposals?: { directory: string; allowedEnvironment: string };
};

let child: ChildProcess | undefined;
let current: Serving | undefined;
let currentLog: string | undefined;
let starts = 0;

const exited = (process: ChildProcess) =>
  process.exitCode !== null || process.signalCode !== null;

/** Whether the service answers `/readyz` with a success: a snapshot is served. */
async function ready(): Promise<boolean> {
  try {
    const response = await fetch(`${settings.serviceUrl}/readyz`);
    return response.ok;
  } catch {
    return false;
  }
}

/** Stops `target serve` if the tests started it, and waits until it has exited. */
export async function stopService(): Promise<void> {
  const running = child;
  child = undefined;
  current = undefined;
  if (!running || exited(running)) {
    return;
  }
  const gone = new Promise<void>(resolve => running.once('exit', () => resolve()));
  running.kill('SIGTERM');
  const killer = setTimeout(() => running.kill('SIGKILL'), 10_000);
  await gone;
  clearTimeout(killer);
}

/**
 * Starts `target serve` on one of the ingested data directories, after stopping the one that
 * runs, and waits until it serves a snapshot. Its log goes to a file of the run, and its
 * process id to the list `scripts/e2e.sh` checks at the end.
 */
export async function startService(serving: Serving): Promise<void> {
  await stopService();
  starts += 1;
  const logFile = path.join(settings.work, 'logs', `serve-${starts}.log`);
  const log = fs.openSync(logFile, 'a');
  const started = spawn(
    settings.bin,
    [
      'serve',
      '--listen',
      `127.0.0.1:${settings.port}`,
      '--data-dir',
      dataDir(serving.catalog),
      ...(serving.proposals
        ? [
            '--proposals-dir',
            serving.proposals.directory,
            '--allow-environment',
            serving.proposals.allowedEnvironment,
          ]
        : []),
    ],
    {
      // Nothing of the environment of the run but the token: no catalog, so no refresh.
      env: { TARGET_API_TOKEN: serving.token ?? settings.token },
      stdio: ['ignore', log, log],
    },
  );
  fs.closeSync(log);
  fs.appendFileSync(path.join(settings.work, 'serve.pids'), `${started.pid}\n`);
  child = started;
  current = serving;
  currentLog = logFile;

  const deadline = Date.now() + 30_000;
  while (!(await ready())) {
    if (exited(started)) {
      throw new Error(
        `target serve exited at start: see logs/serve-${starts}.log of the run`,
      );
    }
    if (Date.now() > deadline) {
      throw new Error('target serve did not serve a snapshot within 30 s');
    }
    await new Promise(resolve => setTimeout(resolve, 100));
  }
}

/** Starts the service unless it already runs exactly so. */
export async function ensureService(serving: Serving): Promise<void> {
  const same =
    child !== undefined &&
    !exited(child) &&
    current?.catalog === serving.catalog &&
    current?.token === serving.token &&
    current?.proposals?.directory === serving.proposals?.directory &&
    current?.proposals?.allowedEnvironment === serving.proposals?.allowedEnvironment;
  if (!same) {
    await startService(serving);
  }
}

/**
 * One answer of the service read directly, from the test process and never from the browser:
 * what the page is compared with. Needs the service started with the token of the run.
 */
export async function fromService<T>(pathAndQuery: string): Promise<T> {
  return JSON.parse(await textFromService(pathAndQuery)) as T;
}

/** The same, for an answer that is a text and not JSON: a proposal as YAML. */
export async function textFromService(pathAndQuery: string): Promise<string> {
  const response = await fetch(`${settings.serviceUrl}${pathAndQuery}`, {
    headers: { Authorization: `Bearer ${settings.token}` },
  });
  if (!response.ok) {
    throw new Error(`the service answered ${response.status} to ${pathAndQuery}`);
  }
  return response.text();
}

/** The requests in the log of the service that runs, or ran last: one record each. */
export function requestsLogged(): { method: string; route: string }[] {
  if (!currentLog) {
    return [];
  }
  return fs
    .readFileSync(currentLog, 'utf8')
    .split('\n')
    .filter(line => line.startsWith('{') && line.endsWith('}'))
    .map(line => JSON.parse(line) as { message: string; method: string; route: string })
    .filter(({ message }) => message === 'request');
}
