import {
  expect,
  test as base,
  type BrowserContext,
  type Page,
} from '@playwright/test';
import { APP_URL, PROXY_PATH, settings } from './settings';

type SeenRequest = {
  method: string;
  url: string;
  headers: Record<string, string>;
  body: string | null;
};
type SeenResponse = {
  url: string;
  status: number;
  headers: Record<string, string>;
  body: string;
};

/**
 * A request the page left behind, by navigating away or by closing, may never give its
 * headers or its body: what is not read within this time is recorded without them.
 */
const READ_TIMEOUT_MS = 5_000;

function within<T>(reading: Promise<T>, otherwise: T): Promise<T> {
  return Promise.race([
    reading.catch(() => otherwise),
    new Promise<T>(resolve => setTimeout(() => resolve(otherwise), READ_TIMEOUT_MS)),
  ]);
}

/**
 * Everything one test's browser sent, received and said: every request with its headers,
 * every response with its body, every console message and page error, and the HTML of the
 * page each time the test looked. The checks every test ends with are made on it.
 */
export class Seen {
  readonly requests: SeenRequest[] = [];
  readonly responses: SeenResponse[] = [];
  readonly console: string[] = [];
  readonly pages: string[] = [];
  readonly #page: Page;
  readonly #pending: Promise<void>[] = [];

  constructor(page: Page, context: BrowserContext) {
    this.#page = page;
    context.on('request', request => {
      // Recorded at once, with the headers the page set; the ones the browser adds, such
      // as cookies, replace them when they are known.
      const seen: SeenRequest = {
        method: request.method(),
        url: request.url(),
        headers: request.headers(),
        body: request.postData(),
      };
      this.requests.push(seen);
      this.#pending.push(
        within(request.allHeaders(), seen.headers).then(headers => {
          seen.headers = headers;
        }),
      );
    });
    context.on('response', response => {
      this.#pending.push(
        (async () => {
          const headers = await within(response.allHeaders(), response.headers());
          // A redirect or an aborted request has no body to read.
          const body = await within(response.text(), '');
          this.responses.push({
            url: response.url(),
            status: response.status(),
            headers,
            body,
          });
        })(),
      );
    });
    context.on('console', message => this.console.push(message.text()));
    context.on('weberror', error => this.console.push(String(error.error())));
  }

  /** Keeps the HTML of the page as it is now, for the checks at the end of the test. */
  async look(): Promise<void> {
    this.pages.push(await this.#page.content().catch(() => ''));
  }

  /** Waits until every request and response seen so far is recorded. */
  async settled(): Promise<void> {
    while (this.#pending.length > 0) {
      await Promise.all(this.#pending.splice(0));
    }
  }

  /** The requests to the TARGET API: by its paths, wherever they were sent. */
  targetRequests(): SeenRequest[] {
    return this.requests.filter(request => {
      const url = new URL(request.url);
      return (
        url.pathname.includes('/api/v1/') || url.pathname.startsWith('/api/proxy/')
      );
    });
  }

  /** The responses of the TARGET API through the proxy whose path ends with `route`. */
  targetResponses(route: string): SeenResponse[] {
    return this.responses.filter(
      response =>
        new URL(response.url).pathname === `${PROXY_PATH}api/v1/${route}`,
    );
  }

  /**
   * Where a secret text was found: in a request, a response, a console message or a page.
   * The places are named and the text is not, so a failure never prints a token.
   */
  whereIs(secret: string): string[] {
    const found: string[] = [];
    const has = (text: string | null | undefined) => Boolean(text?.includes(secret));
    for (const request of this.requests) {
      const where = `${request.method} ${new URL(request.url).pathname}`;
      if (has(request.url)) found.push(`the address of a request to ${where}`);
      if (has(request.body)) found.push(`the body of the request ${where}`);
      for (const [name, value] of Object.entries(request.headers)) {
        if (has(value)) found.push(`the header ${name} of the request ${where}`);
      }
    }
    for (const response of this.responses) {
      const where = new URL(response.url).pathname;
      if (has(response.body)) found.push(`the body of the response of ${where}`);
      for (const [name, value] of Object.entries(response.headers)) {
        if (has(value)) found.push(`the header ${name} of the response of ${where}`);
      }
    }
    this.console.forEach((message, index) => {
      if (has(message)) found.push(`console message ${index + 1}`);
    });
    this.pages.forEach((html, index) => {
      if (has(html)) found.push(`the HTML of the page, look ${index + 1}`);
    });
    return found;
  }

  /**
   * What holds for every test, whatever it does:
   *
   * - the TARGET token is in no request, no response, no console message and no page;
   * - the browser talks to the application's address and to nothing else, so never to the
   *   service itself;
   * - every request to the TARGET API goes to the proxy endpoint, with GET, and carries a
   *   credential, which is the user's Backstage one since it is not the TARGET token.
   */
  async check(): Promise<void> {
    await this.look();
    await this.settled();
    expect(this.whereIs(settings.token), 'the TARGET token reached the browser').toEqual([]);

    const elsewhere = this.requests
      .map(request => new URL(request.url))
      .filter(url => /^https?:$/.test(url.protocol) && url.origin !== APP_URL)
      .map(url => url.origin);
    expect(
      [...new Set(elsewhere)],
      'requests to an address other than the application',
    ).toEqual([]);

    const wrong = this.targetRequests()
      .filter(request => {
        const url = new URL(request.url);
        return !(
          request.method === 'GET' &&
          url.origin === APP_URL &&
          url.pathname.startsWith(`${PROXY_PATH}api/v1/`) &&
          /^Bearer .+/.test(request.headers.authorization ?? '')
        );
      })
      .map(request => `${request.method} ${request.url}`);
    expect(
      wrong,
      'TARGET API requests that are not a GET with a credential to the proxy endpoint',
    ).toEqual([]);
  }
}

/** `test` with the recorder of the browser's traffic, checked at the end of every test. */
export const test = base.extend<{ seen: Seen }>({
  seen: [
    async ({ page, context }, use) => {
      const seen = new Seen(page, context);
      await use(seen);
      await seen.check();
    },
    { auto: true },
  ],
});

export { expect };

/**
 * Opens a path of the application as a guest. The sign-in page of the test application has
 * one provider; once the guest has entered, the page asked for is shown, and a later
 * navigation of the same browser context is not asked to sign in again.
 */
export async function enter(page: Page, path: string): Promise<void> {
  await page.goto(path);
  const signIn = page.getByRole('button', { name: 'Enter' });
  const application = page.getByRole('navigation', { name: 'sidebar nav' });
  await expect(signIn.or(application)).toBeAttached();
  if (await signIn.isVisible()) {
    await signIn.click();
  }
  await expect(application).toBeAttached();
}

/** The entity names of the Targets table, in the order shown. */
export async function tableNames(page: Page): Promise<string[]> {
  const cells = page
    .getByRole('grid', { name: 'Data table' })
    .getByRole('rowheader')
    .getByRole('link');
  return cells.allInnerTexts();
}
