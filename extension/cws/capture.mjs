// Capture release art from the project's SVG and real extension UI, using an
// empty profile. The public GitHub screenshot is the only network-dependent one.
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { chromium } from 'playwright';
import { ROOT } from '../../site/paths.mjs';

const dir = ROOT + '/extension/dist/chrome';
const out = ROOT + '/extension/cws/images';
mkdirSync(out, { recursive: true });
const context = await chromium.launchPersistentContext('', {
  channel: 'chromium', headless: true, viewport: { width: 1280, height: 800 },
  locale: 'zh-TW', colorScheme: 'light', reducedMotion: 'reduce',
  args: ['--disable-extensions-except=' + dir, '--load-extension=' + dir],
});
context.setDefaultTimeout(16000);

async function capture(page, name, transparent = false) {
  await page.bringToFront();
  await page.mouse.move(2, 2);
  await page.waitForFunction(() => document.fonts.status === 'loaded', undefined, { polling: 50 });
  const path = (name === 'options' || name === 'reader' ? ROOT + '/docs/extension-' : out + '/') + name + '.png';
  await page.screenshot({ path, omitBackground: transparent });
  console.log(name, page.viewportSize());
}

async function graphics() {
  const page = await context.newPage();
  await page.goto(new URL('./graphics.html', import.meta.url).href);
  for (const [width, height] of [[440, 280], [1400, 560]]) {
    await page.setViewportSize({ width, height });
    await capture(page, 'promo-' + width);
  }
  await page.setViewportSize({ width: 128, height: 128 });
  await page.evaluate(() => document.documentElement.setAttribute('data-icon', ''));
  await page.locator('.icon').evaluate((img) => img.decode());
  await capture(page, 'icon-128', true);
  await page.close();
}

async function repository() {
  const page = await context.newPage();
  const response = await page.goto('https://github.com/doggy8088/mhtml/blob/main/README.md');
  assert.equal(response.status(), 200);
  const action = page.locator('button.mhtml-pretty:has(+ a[href*="/raw/"])').first();
  await action.waitFor();
  assert.equal(await action.evaluate((el) => el.nextElementSibling.textContent.trim()), 'Raw');
  await page.evaluate(() => document.fonts.ready);
  await action.evaluate((el) => window.scrollBy({ top: el.getBoundingClientRect().top - 23, behavior: 'instant' }));
  await action.focus();
  await capture(page, 'github');
  const [reader] = await Promise.all([context.waitForEvent('page'), action.click()]);
  await reader.locator('#download:enabled').waitFor();
  assert.equal(await reader.locator('#filename').textContent(), 'README.md');
  await reader.close();
  await page.close();
}

async function reading() {
  const worker = context.serviceWorkers()[0] || await context.waitForEvent('serviceworker');
  const options = await context.newPage();
  await options.goto(worker.url().replace('background.js', 'options.html'));
  const preview = options.frameLocator('iframe').first();
  await preview.locator('h1').waitFor();
  await options.locator('input[name="autoConvert"]').check();

  async function theme(name) {
    await options.bringToFront();
    await options.locator('input[value="' + name + '"]').check();
    await preview.locator('html[data-theme="' + name + '"] h1').waitFor();
  }
  async function captureNote(name, content, style, image) {
    await theme(style);
    await options.locator('#open').click();
    await options.locator('#file').setInputFiles({
      name, mimeType: 'text/markdown', buffer: Buffer.from(content),
    });
    await options.getByText(name, { exact: true }).waitFor();
    const [reader] = await Promise.all([context.waitForEvent('page'), options.locator('#read').click()]);
    if (style === 'dark') await reader.emulateMedia({ colorScheme: 'dark' });
    const note = reader.frameLocator('iframe');
    await note.locator('html[data-theme="' + style + '"] .th-sort').first().waitFor();
    assert.doesNotMatch(await note.locator('body').innerText(), /PARSE ERROR/);
    assert.equal(await note.locator('.math-error, merror').count(), 0);
    await capture(reader, image);
    await reader.close();
  }

  await theme('airmail');
  await preview.locator('.air-cover').waitFor();
  await capture(options, 'options');
  await captureNote('夜市散步筆記.md', `# 夜市散步筆記

三個人，兩小時，從巷口吃到街尾。我們約好，**每樣小吃都要分著吃**。

## 今晚的分食清單

| 時間 | 地點 | 想吃的東西 | 點餐筆記 | 金額 |
| --- | --- | --- | --- | ---: |
| 18:30 | 廟口的老攤子 | 胡椒餅 | 趁熱切成三份，小心肉汁燙口 | 60 元 |
| 19:00 | 榕樹下的騎樓 | 蚵仔煎 | 甜辣醬另外放，先吃酥脆的邊 | 80 元 |
| 19:30 | 老戲院對面 | 烤玉米 | 選一支糯米玉米，一半刷沙茶 | 85 元 |
| 20:00 | 往河堤的路口 | 花生捲冰淇淋 | 芋頭和鳳梨各一球，記得加香菜 | 45 元 |

## 散步路線

從廟口出發，走過老戲院，最後到河邊看燈。`, 'night-market', 'night-market');

  await captureNote('河濱單車紀錄.md', `# 河濱單車紀錄

從碼頭沿著河岸騎到觀景橋，兩段路一共騎了 **15 公里**。扣掉休息時間，平均時速是多少？

| 路段 | 距離 | 騎乘時間 | 平均時速 |
| --- | ---: | ---: | ---: |
| 碼頭到河濱公園 | 6 公里 | 20 分鐘 | 18 km/h |
| 河濱公園到觀景橋 | 9 公里 | 24 分鐘 | 22.5 km/h |

## 計算全程平均時速

先把騎乘時間從分鐘換算成小時，再用總距離除以總時數，得到平均時速，單位是 km/h。

$$
v = \\frac{6+9}{(20+24)/60} \\approx 20.45
$$

~~~javascript
function averageSpeed(km, minutes) {
  return km / (minutes / 60);
}

const speed = averageSpeed(15, 44);
console.log(speed.toFixed(2));
~~~`, 'dark', 'reader');

  await theme('majolica');
  const raw = await context.newPage();
  const file = 'https://notes.example.org/coffee.md';
  await raw.route(file, (route) => route.fulfill({
    contentType: 'text/markdown; charset=utf-8',
    headers: { 'content-security-policy': "default-src 'none'; style-src 'unsafe-inline'; sandbox" },
    body: `# 手沖咖啡練習

用同一支豆子練習，**一次只調整一個變因**。今天先固定水溫和研磨度，觀察注水速度對風味的影響。

## 從磨豆到品飲

~~~mermaid
flowchart LR
  A[研磨咖啡豆] --> B[悶蒸 30 秒] --> C[分段注水] --> D[記錄風味]
~~~

## 一杯咖啡要用多少水？

粉水比為 $1 : 15$ 時，取 $16$ 克咖啡粉，需要 $16 \\times 15 = 240$ 克熱水。

> 水溫先固定在 92 °C，放涼後再嘗一次。`,
  }));
  await raw.goto(file);
  await raw.locator('html[data-theme="majolica"] .mermaid-rendered svg').waitFor();
  await raw.locator('math').first().waitFor();
  assert.doesNotMatch(await raw.locator('body').innerText(), /PARSE ERROR/);
  await capture(raw, 'raw');
  await raw.close();
  await options.close();
}

try {
  await graphics();
  await reading();
  if (!process.argv.includes('--offline')) await repository();
} finally {
  await context.close();
}
