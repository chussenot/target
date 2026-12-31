import { Client } from '@modelcontextprotocol/sdk/client/index.js';
import { StreamableHTTPClientTransport } from '@modelcontextprotocol/sdk/client/streamableHttp.js';
const B=`http://localhost:${process.argv[2]}/api`;
const g=await (await fetch(B+'/auth/guest/refresh',{method:'POST',headers:{'x-requested-with':'XMLHttpRequest'}})).json().catch(()=>({}));
for (const [n,t] of [['agents','agent-token-0123456789'],['wrongperm','wrongperm-token-0123456789'],['guest',g?.backstageIdentity?.token],['none',null]]) {
  if (n==='guest'&&!t) { console.log('guest: no token', JSON.stringify(g).slice(0,150)); continue; }
  try { const c=new Client({name:'s',version:'0'});
    await c.connect(new StreamableHTTPClientTransport(new URL(B+'/mcp-actions/v1/target'),{requestInit:{headers:t?{Authorization:'Bearer '+t}:{}}}));
    console.log(n,'tools:',(await c.listTools()).tools.map(x=>x.name).join(',')||'(none)');
    for (const name of ['target.who','target.checked']) { const r=await c.callTool({name,arguments:{}}); console.log('  ',name,JSON.stringify(r.content[0].text).slice(0,230)); }
    await c.close();
  } catch(e){ console.log(n,'FAIL',String(e).replace(/\s+/g,' ').slice(0,330)); }
  if (t) { const r=await fetch(B+'/target/.backstage/actions/v1/actions/target:checked/invoke',{method:'POST',headers:{Authorization:'Bearer '+t,'content-type':'application/json'},body:'{}'}); console.log('   direct',r.status,(await r.text()).replace(/\s+/g,' ').slice(0,170)); }
}
