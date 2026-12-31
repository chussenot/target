import type { Config } from '@backstage/config';
import { InputError } from '@backstage/errors';

/** Where the TARGET service is, and the token it asks for. */
export interface TargetConfig {
  /** Without a slash at its end. */
  readonly baseUrl: string;
  readonly token: string;
}

/**
 * `target.baseUrl` and `target.token` of the Backstage configuration. An error names the key and
 * never its value: it ends in the log of the instance.
 */
export function readTargetConfig(config: Config): TargetConfig {
  const baseUrl = config.getString('target.baseUrl');
  if (!isServiceAddress(baseUrl)) {
    throw new InputError(
      'Invalid `target.baseUrl` in the configuration: expected an http or https address without credentials, query or fragment',
    );
  }
  const token = config.getString('target.token');
  // What a header can hold. `fetch` refuses the rest with an error that quotes the token.
  if (!/^[\x21-\x7e]+$/.test(token)) {
    throw new InputError(
      'Invalid `target.token` in the configuration: expected printable ASCII characters without a space or a line break',
    );
  }
  return { baseUrl: baseUrl.replace(/\/+$/, ''), token };
}

function isServiceAddress(value: string): boolean {
  if (!URL.canParse(value)) {
    return false;
  }
  const url = new URL(value);
  return (
    ['http:', 'https:'].includes(url.protocol) &&
    !url.username &&
    !url.password &&
    !/[?#]/.test(value)
  );
}
