// usage: NODE_PATH=<scratch>/viz/node_modules node run.js <scratch>/viz
const path = require('path'), fs = require('fs'), zlib = require('zlib');
const { chromium } = require('playwright');
const work = process.argv[2];
const esbuild = require(path.join(work, 'node_modules/esbuild'));
const nodePaths = [path.join(work, 'node_modules')];
const build = o => esbuild.build({ bundle: true, minify: true, format: 'iife', nodePaths, logLevel: 'error',
  loader: { '.css': 'empty' }, define: { 'process.env.NODE_ENV': '"production"' }, ...o });

async function sizes() {
  const entries = {
    'cytoscape': "export {default} from 'cytoscape'",
    'cytoscape + cytoscape-dagre': "export {default as c} from 'cytoscape'; export {default as d} from 'cytoscape-dagre'",
    'cytoscape + cytoscape-elk (with elkjs)': "export {default as c} from 'cytoscape'; export {default as e} from 'cytoscape-elk'",
    'sigma + graphology': "export {default as s} from 'sigma'; export {default as g} from 'graphology'",
    '@dagrejs/dagre alone': "export * from '@dagrejs/dagre'",
  };
  for (const [name, contents] of Object.entries(entries)) {
    const r = await build({ stdin: { contents, resolveDir: work }, write: false, format: 'esm' });
    const b = r.outputFiles[0].contents;
    console.log('SIZE', name, 'min', b.length, 'gzip', zlib.gzipSync(b, { level: 9 }).length);
  }
}

(async () => {
  if (!process.env.ONLY) await sizes();
  await build({ entryPoints: [path.join(__dirname, 'bench.js')], outfile: path.join(work, 'out/bench.js') });
  fs.writeFileSync(path.join(work, 'out/index.html'),
    '<!doctype html><body style="margin:0"><div id="c" style="width:1280px;height:800px"></div><script src="bench.js"></script>');
  const browser = await chromium.launch({ args: ['--enable-unsafe-swiftshader', '--use-angle=swiftshader'] });
  const sc = [];
  for (const lib of ['cy-canvas', 'cy-webgl', 'sigma']) for (const size of [500, 'all']) sc.push({ lib, size });
  sc.push({ lib: 'cy-canvas', size: 500, compound: true }, { lib: 'cy-webgl', size: 500, compound: true });
  for (const layout of ['dagre', 'elk']) for (const compound of [false, true]) sc.push({ lib: 'cy-canvas', size: 500, layout, compound });
  sc.push({ lib: 'cy-canvas', size: 'all', compound: true },
    { lib: 'cy-canvas', size: 1500, layout: 'dagre' }, { lib: 'cy-canvas', size: 1500, layout: 'elk' });
  let first = true;
  for (const s of sc) {
    if (process.env.ONLY && !JSON.stringify(s).includes(process.env.ONLY)) continue;
    const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
    const errors = []; page.on('pageerror', e => errors.push(e.message)); page.on('console', m => m.type() !== 'log' && errors.push(m.text()));
    await page.goto('file://' + path.join(work, 'out/index.html'));
    if (first) { first = false; console.log('ENV', browser.version(), await page.evaluate(() => { const gl = document.createElement('canvas').getContext('webgl2');
      return gl ? gl.getParameter(gl.getExtension('WEBGL_debug_renderer_info').UNMASKED_RENDERER_WEBGL) : 'no webgl2'; })); }
    let timer;
    try {
      const r = await Promise.race([page.evaluate(x => window.run(x), s), new Promise((_, j) => timer = setTimeout(() => j(new Error('timeout 180s')), 180000))]);
      await page.screenshot({ path: path.join(work, `out/${s.lib}-${s.size}-${s.layout || 'preset'}${s.compound ? '-c' : ''}.png`), timeout: 60000 }).catch(() => {});
      console.log('RUN', JSON.stringify(s), JSON.stringify(r, (k, v) => typeof v === 'number' ? Math.round(v) : v));
    } catch (e) { console.log('FAIL', JSON.stringify(s), e.message.split('\n')[0]); }
    clearTimeout(timer);
    if (errors.length) console.log('  errors', [...new Set(errors)].slice(0, 3).join(' | ').slice(0, 400));
    await Promise.race([page.close(), new Promise(r => setTimeout(r, 5000))]);
  }
  await browser.close();
})();
