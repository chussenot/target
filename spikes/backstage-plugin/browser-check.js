// usage: node browser-check.js <frontend-url>   (NODE_PATH must reach playwright)
// Opens /target, signs in as guest if asked, prints the result and the proxy calls.
const { chromium } = require('playwright');
(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage();
  const calls = [], errors = [];
  page.on('request', r => r.url().includes('/api/proxy/') && calls.push({ method: r.method(), url: r.url(), authorization: r.headers().authorization ? 'present' : 'absent' }));
  page.on('console', m => ['error', 'warning'].includes(m.type()) && errors.push(m.text()));
  await page.goto(process.argv[2] + '/target');
  const result = page.getByTestId('target-result');
  const enter = page.getByRole('button', { name: /enter/i });
  await result.or(enter).first().waitFor({ timeout: 90000 }).catch(() => {});
  if (await enter.isVisible().catch(() => false)) { console.log('sign-in page shown, entering as guest'); await enter.click(); }
  await result.filter({ hasNotText: 'loading' }).waitFor({ timeout: 90000 }).catch(() => {});
  console.log('page result:', (await result.textContent().catch(() => '(none)')).slice(0, 200));
  console.log('proxy calls:', JSON.stringify(calls));
  console.log('sidebar entry:', await page.getByRole('link', { name: 'TARGET' }).count());
  console.log('console:', errors.map(e => e.slice(0, 160)).slice(0, 4));
  await page.screenshot({ path: process.argv[3] || 'page.png' });
  await browser.close();
})();
