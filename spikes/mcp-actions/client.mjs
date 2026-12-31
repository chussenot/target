// A standard MCP client as each principal, then the registry endpoint and the proxy endpoint.
// Usage: node client.mjs PORT
import { Client } from '@modelcontextprotocol/sdk/client/index.js';
import { StreamableHTTPClientTransport } from '@modelcontextprotocol/sdk/client/streamableHttp.js';

const api = `http://localhost:${process.argv[2]}/api`;
const guest = await (await fetch(`${api}/auth/guest/refresh`, {
  method: 'POST', headers: { 'x-requested-with': 'XMLHttpRequest' } })).json().catch(() => ({}));
const principals = {
  'agents: mcp-actions and target': 'agent-token-0123456789',
  'unrestricted': 'unrestricted-token-0123456789',
  'mcponly: mcp-actions': 'mcponly-token-0123456789',
  'byname: target by permission name': 'byname-token-0123456789',
  'proxyonly: proxy': 'proxyonly-token-0123456789',
  'other: catalog': 'other-token-0123456789',
  'guest, a user': guest?.backstageIdentity?.token,
  'no credentials': null,
};
const short = (text, length = 110) => String(text).replace(/\s+/g, ' ').slice(0, length);
const headers = token => (token ? { Authorization: `Bearer ${token}` } : {});
const connect = async token => {
  const client = new Client({ name: 'spike', version: '0' });
  const transport = new StreamableHTTPClientTransport(new URL(`${api}/mcp-actions/v1/target`),
    { requestInit: { headers: headers(token) } });
  await client.connect(transport);
  return [client, transport];
};
const call = async (client, name, args = {}) => {
  try {
    const result = await client.callTool({ name, arguments: args });
    return [result, result.isError ? short(result.content[0].text) : short(JSON.stringify(result.structuredContent))];
  } catch (error) { return [null, `protocol error: ${short(error)}`]; }
};
const status = async (url, token, init = {}) =>
  (await fetch(url, { ...init, headers: { ...headers(token), 'content-type': 'application/json' } })).status;

for (const [name, token] of Object.entries(principals)) {
  console.log(`== ${name}`);
  if (name.startsWith('guest') && !token) { console.log('   no user token from the guest provider'); continue; }
  try {
    const [client, transport] = await connect(token);
    if (name.startsWith('agents')) {
      console.log(`   server ${JSON.stringify(client.getServerVersion())}, protocol ${transport.protocolVersion}`);
    }
    const tools = (await client.listTools()).tools;
    console.log(`   tools: ${tools.map(tool => tool.name).join(' ') || '(none)'}`);
    for (const tool of ['target.who', 'target.checked', 'target.usersonly']) {
      console.log(`   ${tool}: ${(await call(client, tool))[1]}`);
    }
    if (name.startsWith('agents')) {
      console.log(`   annotations: ${JSON.stringify(tools[0].annotations)}`);
      console.log(`   unknown key: ${(await call(client, 'target.who', { zzz: 1 }))[1]}`);
      for (const e of ['input', 'notfound', 'busy', 'plain']) {
        console.log(`   error ${e}: ${(await call(client, 'target.fail', { e }))[1]}`);
      }
      const [big] = await call(client, 'target.fail', { e: 'big' });
      console.log(`   an output of 60,000 characters arrives as ${JSON.stringify(big).length}:`
        + ` text ${big.content[0].text.length}, structuredContent ${JSON.stringify(big.structuredContent).length}`);
      console.log(`   target.excluded: ${(await call(client, 'target.excluded'))[1]}`);
    }
    await client.close();
  } catch (error) { console.log(`   MCP refused: ${short(error)}`); }
  const invoke = action => status(`${api}/target/.backstage/actions/v1/actions/target:${action}/invoke`, token,
    { method: 'POST', body: '{}' });
  console.log(`   registry endpoint: checked ${await invoke('checked')}, excluded ${await invoke('excluded')}`);
  console.log(`   proxy endpoint: ${await status(`${api}/proxy/target/api/v1/snapshots`, token)}`);
}

console.log('== another backend plugin of the instance, with its own credentials');
console.log(`   ${short(await (await fetch(`${api}/caller/run`)).text(), 520)}`);
