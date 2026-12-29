// usage: node dg-run.js http://localhost:7201   (dev app running with DependencyGraphPage)
const { chromium } = require('playwright');
(async () => {
  const browser = await chromium.launch();
  for (const size of [500, 1500]) {
    const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
    await page.goto(process.argv[2] + '/target?size=' + size);
    await page.getByRole('button', { name: /enter/i }).click({ timeout: 90000 });
    const t0 = Date.now();
    await page.waitForFunction(() => { const s = document.querySelector('svg#dependency-graph');
      return s && s.parentElement.style.visibility === 'visible'; }, null, { timeout: 180000 });
    const render = Date.now() - t0;
    await page.waitForTimeout(2000);
    const r = await page.evaluate(async () => {
      const svg = document.querySelector('svg#dependency-graph'), d = [];
      const raf = () => new Promise(r => requestAnimationFrame(r));
      let last = await raf();
      for (let i = 0; i < 30; i++) {
        svg.dispatchEvent(new WheelEvent('wheel', { deltaY: i % 10 < 5 ? -100 : 100, clientX: 700, clientY: 400, bubbles: true }));
        const t = await raf(); d.push(t - last); last = t;
      }
      d.sort((a, b) => a - b);
      return { domElements: svg.querySelectorAll('*').length, zoomMedian: Math.round(d[15]), zoomMax: Math.round(d[29]) };
    });
    console.log('DependencyGraph', size, JSON.stringify({ renderMs: render, ...r }));
    await page.screenshot({ path: `dg-${size}.png` });
    await page.close();
  }
  await browser.close();
})();
