// Exercise a real, unpacked extension in an isolated profile. All web content
// is synthetic. No credentials, GitHub connection or local server required.
import assert from 'node:assert/strict';
import { mkdtemp, readFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { chromium } from 'playwright';
import { THEMES } from '../../site/paths.mjs';

const markdown = [
  '# Reading list', '', '## Books', '', '[Next](next.md) [Books](#books)', '',
  '**閱讀筆記**  ', '第二行', '', '- [x] Finished', '- [ ] Planned', '',
  '| Book | Rank |', '| --- | --- |', '| Z | 2 |', '| A | 1 |', '',
  'Price $x^2$ and "text" ...', '',
  '~~~rust', 'let x = 1;', '~~~', '',
  '~~~mermaid', 'flowchart LR', '  A --> B', '~~~', '',
  '<script>document.body.remove()</script>', '<img onerror="bad()" alt="empty">', '',
].join('\n');
const gist = 'https://gist.github.com/example/aa11';
const repo = 'https://github.com/example/demo';
const files = 'https://files.example.org/docs/';
const sandbox = "default-src 'none'; style-src 'unsafe-inline'; sandbox";

async function serve(route) {
  const { origin, hostname, pathname } = new URL(route.request().url());
  if (hostname === 'files.example.org' || pathname.includes('/raw/')) {
    const contentType = pathname.includes('typed') ? 'text/markdown' : pathname.includes('web') ? 'text/html' : 'text/plain';
    return route.fulfill({
      contentType: contentType + '; charset=utf-8',
      headers: { 'access-control-allow-origin': '*', 'content-security-policy': sandbox },
      body: contentType === 'text/html' ? '<p>Keep this page</p>' : markdown,
    });
  }
  const body = origin === 'https://gist.github.com' ?
    '<div class="file-actions"><a href="/example/aa11/raw/abc/file.md">Raw</a></div>' +
    '<div class="file-actions"><a href="/example/aa11/raw/abc/other.js">Raw</a></div>' :
    '<a data-testid="raw-button" href="/example/demo/raw/main/docs/README.md?token=secret">Raw</a>' +
    '<div class="markdown-body"><a id="raw-url" href="/example/demo/raw/main/fake.md">Raw</a></div>';
  return route.fulfill({ contentType: 'text/html; charset=utf-8', body: '<!doctype html>' + body });
}

async function theme(page, name) {
  await page.waitForFunction((expected) => {
    const doc = document.querySelector('iframe')?.contentDocument;
    return doc?.documentElement?.dataset.theme === expected && doc.querySelector('h1') !== null;
  }, name);
}

async function copy(page, rich) {
  await page.bringToFront();
  await page.locator('header.app-bar, nav.mhtml-reader').getByRole('button', { name: '複製', exact: true }).click();
  const message = rich ? '已複製美化版與 Markdown 原文' : '已複製 Markdown 原文';
  await page.getByText(message, { exact: true }).waitFor();
}

function checkRichText(html, url) {
  assert.match(html, /<h1[^>]*>Reading list<\/h1>/);
  assert.match(html, /<strong>閱讀筆記<\/strong>/);
  assert.match(html, /<th[^>]*>Book<\/th>/);
  assert.match(html, /<pre[^>]*style="[^"]*background-color/);
  assert.ok(html.includes('href="' + new URL('next.md', url).href + '"'));
  assert.ok(html.includes('href="' + url + '#books"'));
  assert.doesNotMatch(html, /(?:chrome|moz|safari-web)-extension:/);
  assert.ok(html.includes('[x]') && html.includes('[ ]'));
  assert.doesNotMatch(html, /<script|<button|<input|<style|onerror=|token=secret|document.body.remove|table-tools|code-lang|col-resize|h-anchor|顯示原文|偏好設定/i);
}

test('unpacked extension', { timeout: 90000 }, async (t) => {
  const edge = process.env.MHTML_CHANNEL === 'msedge';
  const dir = fileURLToPath(new URL(edge ? '../dist/edge' : '../dist/chrome', import.meta.url));
  const context = await chromium.launchPersistentContext('', {
    headless: true, channel: edge ? 'msedge' : 'chromium',
    args: ['--disable-extensions-except=' + dir, '--load-extension=' + dir],
  });
  t.after(() => context.close());
  context.setDefaultTimeout(7000);
  await context.route(/^https?:\/\//, serve);
  const worker = context.serviceWorkers()[0] || await context.waitForEvent('serviceworker');
  const root = worker.url().replace(/background.js$/, '');
  const options = await context.newPage();
  await options.goto(root + 'options.html');
  t.beforeEach(async () => {
    await options.evaluate(() => chrome.storage.local.clear());
    await options.reload();
    await theme(options, 'auto');
  });
  const input = (name) => options.locator('input[name="' + name + '"]');
  const select = (name) => options.locator('label:has(input[value="' + name + '"])').click();
  const picker = (page) => page.getByRole('combobox', { name: '閱讀主題' });

  await t.test('themes, responsive preview, feature controls and persistent preferences', async () => {
    await theme(options, 'auto');
    assert.equal(await input('autoConvert').isChecked(), false);
    assert.equal(await input('theme').count(), THEMES.length);
    for (const name of THEMES) {
      await select(name);
      await theme(options, name);
    }
    const frame = options.frameLocator('iframe').first();
    await frame.locator('.mermaid-rendered svg').waitFor();
    assert.equal(await frame.locator('math').count(), 3);
    await input('toc').check();
    await frame.locator('nav.toc').waitFor();
    await input('tocTitle').fill('章節');
    await input('tocTitle').press('Tab');
    await frame.locator('nav.toc').getByText('章節').waitFor();
    await input('contentOnly').check();
    await frame.locator('math').first().waitFor({ state: 'detached' });
    assert.ok(await input('enhance').isDisabled());
    assert.equal(await frame.locator('nav.toc, .code-copy, .mermaid-rendered').count(), 0);
    await input('contentOnly').uncheck();
    await select('dark');
    await theme(options, 'dark');
    await options.reload();
    await theme(options, 'dark');
    assert.ok(await input('toc').isChecked());
    assert.equal(await input('tocTitle').inputValue(), '章節');
    await options.setViewportSize({ width: 375, height: 812 });
    assert.ok(await options.evaluate(() => document.body.scrollWidth <= innerWidth));
    await options.locator('#expand').click();
    assert.ok(await options.locator('#settings').isHidden());
    await frame.locator('h1').click();
    await options.keyboard.press('Escape');
    assert.ok(await options.locator('#settings').isVisible());
    await options.locator('#reset').click();
    await theme(options, 'auto');
    assert.equal(await input('toc').isChecked(), false);
    await options.setViewportSize({ width: 1280, height: 800 });
  });

  await t.test('quick theme changes sync, retain interactions and update the export', async (t) => {
    await input('autoConvert').check();
    await input('toc').check();
    const raw = await context.newPage();
    t.after(() => raw.close());
    await raw.goto(files + 'reading.md');
    const [reader] = await Promise.all([context.waitForEvent('page'), raw.getByText('另開閱讀器').click()]);
    t.after(() => reader.close());
    const pages = [reader, raw, options];
    async function synced(name) {
      await Promise.all([theme(reader, name), theme(options, name), raw.locator('html[data-theme="' + name + '"] h1').waitFor()]);
      for (const page of pages) assert.equal(await picker(page).inputValue(), name);
      assert.ok(await options.locator('input[value="' + name + '"]').isChecked());
    }
    await synced('auto');
    assert.deepEqual(await picker(reader).evaluate((el) => [...el.options].map((o) => o.value)), THEMES);
    const frame = reader.frameLocator('iframe');
    await frame.locator('.th-sort').first().click();
    const diagram = await frame.locator('.mermaid-rendered svg').elementHandle();
    await raw.getByRole('button', { name: '上一個主題' }).click();
    await synced('night-market');
    await reader.getByRole('button', { name: '下一個主題' }).click();
    await synced('auto');
    await picker(raw).press('ArrowRight');
    await synced('light');
    await picker(reader).press('ArrowLeft');
    await synced('auto');
    await options.locator('#expand').click();
    await picker(options).selectOption('airmail');
    await synced('airmail');
    assert.equal(await frame.locator('.air-cover').count(), 1);
    assert.equal(await raw.locator('.air-cover .mhtml-art svg:visible').count(), 2);
    assert.equal(await diagram.evaluate((node) => node.isConnected), true);
    assert.equal(await frame.locator('tbody td').first().textContent(), 'A');
    assert.ok(await input('toc').isChecked());
    const [download] = await Promise.all([reader.waitForEvent('download'), reader.locator('#download').click()]);
    const html = await readFile(await download.path(), 'utf8');
    assert.match(html, /data-theme="airmail"/);
    assert.doesNotMatch(html, /theme-picker|上一個主題/);
    await reader.locator('#original').click();
    await raw.getByText('顯示原文').click();
    for (const page of [raw, reader]) assert.ok(await picker(page).isDisabled());
    await options.getByRole('button', { name: '下一個主題' }).click();
    await theme(options, 'majolica');
    assert.equal(await reader.locator('#source').textContent(), markdown);
    assert.equal(await raw.locator('pre').textContent(), markdown);
    await reader.locator('#original').click();
    await raw.getByText('美化版').click();
    await synced('majolica');
    assert.equal(await frame.locator('.air-cover').count(), 0);
    assert.equal(await raw.locator('body > .mhtml-art svg:visible').count(), 2);
    await options.locator('#expand').click();
    await input('contentOnly').check();
    for (const page of pages) await page.locator('.theme-picker select:disabled').waitFor();
    await input('contentOnly').uncheck();
    await synced('majolica');
    for (const page of pages) {
      assert.ok(await picker(page).isEnabled());
      await page.setViewportSize({ width: 320, height: 740 });
      assert.ok(await page.evaluate(() => document.body.scrollWidth <= innerWidth));
    }
    await options.setViewportSize({ width: 1280, height: 800 });
    await reader.reload();
    await synced('majolica');
  });

  await t.test('changing the theme only saves that preference and reports storage errors', async () => {
    await picker(options).selectOption('light');
    await theme(options, 'light');
    assert.deepEqual(await options.evaluate(() => chrome.storage.local.get(null)), { theme: 'light' });
    await options.evaluate(() => {
      chrome.storage.local.set = async () => { throw new Error('Storage failed'); };
    });
    await options.getByRole('button', { name: '下一個主題' }).click();
    await options.locator('#status.error').waitFor();
    assert.equal(await picker(options).inputValue(), 'light');
    await theme(options, 'light');
    assert.equal(await options.locator('input[value=light]').isChecked(), true);
  });

  await t.test('rapid changes keep the same passage in view in both readers', async (t) => {
    const raw = await context.newPage();
    t.after(() => raw.close());
    await input('autoConvert').check();
    await raw.route('**/long.md', (route) => route.fulfill({
      contentType: 'text/plain; charset=utf-8', headers: { 'content-security-policy': sandbox },
      body: markdown + Array.from({ length: 30 }, (_, i) => '\n\n## Section ' + i + '\n\n' + 'Text '.repeat(100)).join(''),
    }));
    await raw.goto(files + 'long.md');
    const [reader] = await Promise.all([context.waitForEvent('page'), raw.getByText('另開閱讀器').click()]);
    t.after(() => reader.close());
    const passages = [reader.frameLocator('iframe'), raw].map((doc) =>
      doc.locator('main.markdown-body > h2').filter({ hasText: 'Section 12' }));
    const offset = (loc) => loc.evaluate((el) => el.getBoundingClientRect().top);
    for (const passage of passages) {
      await passage.evaluate((el) => {
        const doc = el.ownerDocument;
        const top = el.getBoundingClientRect().top - (doc.querySelector('nav.mhtml-reader')?.offsetHeight || 0) - 8;
        doc.defaultView.scrollBy({ top, behavior: 'instant' });
      });
    }
    const before = await Promise.all(passages.map(offset));
    await picker(reader).evaluate((el) => {
      for (const value of ['dark', 'majolica', 'light', 'airmail']) {
        el.value = value;
        el.dispatchEvent(new Event('change'));
      }
    });
    await theme(reader, 'airmail');
    await raw.locator('html[data-theme="airmail"] h1').waitFor();
    for (const [i, passage] of passages.entries()) {
      const after = await offset(passage);
      assert.ok(Math.abs(after - before[i]) < 2, 'Section moved from ' + before[i] + ' to ' + after);
    }
    assert.ok(Math.abs(await offset(raw.locator('nav.mhtml-reader'))) < 1);
  });

  await t.test('advanced styles are validated before saving and can be reset', async () => {
    await options.locator('summary').click();
    async function change(name, value) {
      await input(name).fill(value);
      await input(name).press('Tab');
    }
    await change('accent', 'red; color: black');
    await options.locator('#status.error').waitFor();
    assert.deepEqual(await options.evaluate(() => chrome.storage.local.get('accent')), {});
    await change('accent', '#116644');
    await change('width', '77ch');
    await change('lang', 'zh-TW');
    const doc = options.frameLocator('iframe').first();
    await doc.locator('html[lang="zh-TW"]').waitFor();
    assert.equal(await doc.locator('html').evaluate((el) =>
      getComputedStyle(el).getPropertyValue('--mhtml-accent').trim()), '#116644');
    assert.equal(await doc.locator('html').evaluate((el) =>
      getComputedStyle(el).getPropertyValue('--mhtml-max-width').trim()), '77ch');
    await input('defaultStyle').uncheck();
    assert.ok(await input('enhance').isDisabled());
    await options.locator('#reset').click();
    await doc.locator('html:not([lang="zh-TW"]) .mermaid-rendered').waitFor();
    assert.equal(await input('accent').inputValue(), '');
  });

  await t.test('paste, open and drop Markdown without saving source or title in preferences', async () => {
    const editor = options.locator('#markdown');
    const open = options.locator('#open');
    await open.click();
    await editor.fill('# Private notes');
    await options.locator('#title').fill('Local title');
    const [reader] = await Promise.all([context.waitForEvent('page'), editor.press('Control+Enter')]);
    await reader.locator('#download:enabled').waitFor();
    assert.equal(await reader.title(), 'Local title · mhtml');
    assert.equal(await reader.locator('#source').textContent(), '# Private notes');
    await reader.close();
    await options.waitForFunction(async () => !Object.keys(await chrome.storage.session.get(null)).length);
    assert.doesNotMatch(await options.evaluate(async () =>
      JSON.stringify(await chrome.storage.local.get(null))), /Private notes|Local title/);
    await open.click();
    assert.equal(await editor.inputValue(), '');
    assert.equal(await options.locator('#title').inputValue(), '');
    await options.locator('#file').setInputFiles({
      name: 'notes.md', mimeType: 'text/markdown', buffer: Buffer.from('# 選擇檔案'),
    });
    await options.getByText('notes.md', { exact: true }).waitFor();
    assert.equal(await editor.inputValue(), '# 選擇檔案');
    await editor.evaluate((element) => {
      const dataTransfer = new DataTransfer();
      dataTransfer.items.add(new File(['# Drop'], 'other.md'));
      element.dispatchEvent(new DragEvent('drop', { dataTransfer, bubbles: true, cancelable: true }));
    });
    await options.getByText('other.md', { exact: true }).waitFor();
    assert.equal(await editor.inputValue(), '# Drop');
    const [second] = await Promise.all([context.waitForEvent('page'), options.locator('#read').click()]);
    await second.locator('#download:enabled').waitFor();
    assert.equal(await second.locator('#filename').textContent(), 'other.md');
    assert.equal(await second.title(), 'Drop · mhtml');
    await second.close();
  });

  await t.test('opt in on an open Raw tab, view the original, change theme and turn off', async () => {
    const raw = await context.newPage();
    const url = files + 'one.Md?token=secret';
    await raw.goto(url);
    const original = await raw.locator('body').textContent();
    assert.equal(original, markdown);
    await input('autoConvert').check();
    await raw.locator('html[data-theme="auto"] h1').waitFor();
    assert.equal(raw.url(), url);
    assert.equal(await raw.locator('h1').textContent(), 'Reading list');
    assert.equal(await raw.locator('.mermaid-rendered svg').count(), 1);
    assert.equal(await raw.getByText('Next', { exact: true }).evaluate((a) => a.href), files + 'next.md');
    assert.equal(await raw.locator('script:not([type="application/octet-stream"]), [onerror]').count(), 0);
    await raw.getByRole('button', { name: '顯示原文' }).click();
    assert.equal(await raw.locator('pre').textContent(), original);
    await select('majolica');
    await theme(options, 'majolica');
    await raw.getByRole('button', { name: '美化版' }).click();
    await raw.locator('html[data-theme="majolica"] h1').waitFor();
    assert.equal(await raw.locator('.mhtml-reader').count(), 1);
    await raw.getByRole('button', { name: '顯示原文' }).click();
    await input('autoConvert').uncheck();
    await raw.locator('.mhtml-reader').waitFor({ state: 'detached' });
    assert.equal(await raw.locator('body').textContent(), original);
    await raw.close();
  });

  await t.test('a Markdown MIME type is accepted, HTML and other filenames are left intact', async () => {
    await input('autoConvert').check();
    const raw = await context.newPage();
    await raw.goto(files + 'typed.md#books');
    await raw.locator('.mhtml-reader').waitFor();
    assert.equal(await raw.evaluate(() => document.contentType), 'text/markdown');
    for (const path of ['web.md', 'read.md.txt', 'other.txt?name=x.md']) {
      await raw.goto(files + path);
      assert.equal(await raw.locator('.mhtml-reader').count(), 0);
      assert.equal(await raw.locator('body').textContent(), path === 'web.md' ? 'Keep this page' : markdown);
    }
    await raw.close();
    await options.locator('#reset').click();
    await theme(options, 'auto');
  });

  await t.test('a GitHub Raw link opens a sandboxed reader with tables, diagrams and offline HTML export', async (t) => {
    const github = await context.newPage();
    await github.goto(repo + '/blob/main/docs/README.md');
    const button = github.locator('.mhtml-pretty');
    await button.waitFor();
    assert.equal(await button.evaluate((b) => b.nextElementSibling.textContent), 'Raw');
    const [reader] = await Promise.all([context.waitForEvent('page'), button.click()]);
    await theme(reader, 'auto');
    const frame = reader.frameLocator('iframe');
    await frame.locator('.mermaid-rendered svg').waitFor();
    assert.equal(await frame.locator('script:not([type="application/octet-stream"]), [onerror]').count(), 0);
    assert.equal(await frame.locator('math').count(), 1);
    assert.equal(await frame.locator('.code-copy').count(), 1);
    assert.equal(await frame.locator('html').evaluate((node) => node.ownerDocument.compatMode), 'CSS1Compat');
    assert.ok(!(await reader.locator('iframe').getAttribute('sandbox')).includes('allow-scripts'));
    await frame.locator('.th-sort').first().click();
    assert.equal(await frame.locator('tbody td').first().textContent(), 'A');
    const [csv] = await Promise.all([reader.waitForEvent('download'), frame.locator('.table-export').click()]);
    assert.equal(await readFile(await csv.path(), 'utf8'), '\uFEFF"Book","Rank"\r\n"A","1"\r\n"Z","2"\r\n');
    await reader.locator('#original').click();
    assert.equal(await reader.locator('#source').textContent(), markdown);
    await reader.reload();
    await theme(reader, 'auto');
    await select('night-market');
    await theme(reader, 'night-market');
    const [download] = await Promise.all([reader.waitForEvent('download'), reader.locator('#download').click()]);
    assert.equal(download.suggestedFilename(), 'Reading-list.html');
    const html = await readFile(await download.path(), 'utf8');
    assert.ok(html.includes('data-theme="night-market"'));
    assert.ok(html.includes('<base href="' + repo + '/raw/main/docs/">'));
    assert.ok(html.includes('id="mhtml-mermaid-wasm"'));
    assert.ok(!html.includes('token=secret') && !html.includes('document.body.remove()'));
    const folder = await mkdtemp(join(tmpdir(), 'mhtml-test-'));
    t.after(() => rm(folder, { recursive: true, force: true }));
    const file = join(folder, download.suggestedFilename());
    await download.saveAs(file);
    const offline = await context.newPage();
    await offline.route(/^https?:/, (route) => route.abort());
    await offline.goto(pathToFileURL(file).href);
    await offline.locator('.mermaid-rendered svg').waitFor();
    await offline.locator('.th-sort').first().click();
    assert.equal(await offline.locator('tbody td').first().textContent(), 'A');
    await offline.close();
    await reader.close();
    await options.waitForFunction(async () => !Object.keys(await chrome.storage.session.get(null)).length);
    await github.close();
  });

  await t.test('copy follows the visible mode and never derives Markdown from the rendered text', async () => {
    const rows = Array.from({ length: 10 }, (_, i) => '| Note ' + i + ' | ' + (i + 3) + ' |');
    const original = markdown.replace('| A | 1 |', ['| A | 1 |', ...rows].join('\n'));
    const [reader] = await Promise.all([
      context.waitForEvent('page'),
      options.evaluate((data) => chrome.runtime.sendMessage({ type: 'open', data }),
        { name: 'books.md', markdown: original, base: files + 'books.md?token=secret#start' }),
    ]);
    const frame = reader.frameLocator('iframe');
    await frame.locator('.th-sort').first().click();
    // Inspect the actual ClipboardItem without overwriting a developer's clipboard.
    await reader.evaluate(() => {
      document.execCommand = () => false;
      Object.defineProperty(navigator, 'clipboard', { value: {
        async write(items) {
          window.written = await Promise.all(items.map(async (item) => {
            const data = {};
            for (const type of item.types) data[type] = await (await item.getType(type)).text();
            return data;
          }));
        },
        async writeText(text) { window.written = [{ 'text/plain': text }]; },
      } });
    });
    await copy(reader, true);
    const items = await reader.evaluate(() => window.written);
    assert.equal(items.length, 1);
    assert.deepEqual(Object.keys(items[0]), ['text/html', 'text/plain']);
    assert.equal(items[0]['text/plain'], original);
    const rich = items[0]['text/html'];
    checkRichText(rich, files + 'books.md');
    assert.match(rich, /<math\b/);
    assert.match(rich, /<img[^>]+data:image\/svg\+xml/);
    assert.match(rich, />A<\/td>[\s\S]*>Z<\/td>/);
    assert.equal(await frame.locator('.th-sort').count(), 2);
    await frame.locator('input[type=search]').fill('Note 2');
    await picker(reader).selectOption('dark');
    await theme(reader, 'dark');
    await copy(reader, true);
    const [filtered] = await reader.evaluate(() => window.written);
    const background = await frame.locator('body').evaluate((el) => getComputedStyle(el).backgroundColor);
    assert.ok(filtered['text/html'].includes('background-color: ' + background));
    assert.match(filtered['text/html'], />Note 2<\/td>/);
    assert.doesNotMatch(filtered['text/html'], />Note 1<\/td>/);
    assert.equal(filtered['text/plain'], original);
    await reader.locator('#original').click();
    await copy(reader, false);
    assert.deepEqual(await reader.evaluate(() => window.written), [{ 'text/plain': original }]);
    await reader.evaluate(() => { navigator.clipboard.writeText = () => Promise.reject(); });
    await reader.locator('#copy').click();
    await reader.getByText('複製失敗', { exact: false }).waitFor();
    assert.ok(await reader.locator('#copy').isEnabled());
    await input('contentOnly').check();
    await reader.locator('#original').click();
    await frame.locator('math').waitFor({ state: 'detached' });
    await copy(reader, true);
    const [basic] = await reader.evaluate(() => window.written);
    assert.equal(basic['text/plain'], original);
    assert.match(basic['text/html'], /<strong>閱讀筆記<\/strong>/);
    assert.doesNotMatch(basic['text/html'], /font-family|background-color|<math|<svg/);
    await reader.close();
  });

  // Only run in an isolated environment. This exercises real paste events,
  // including on HTTP where navigator.clipboard is unavailable.
  if (process.env.MHTML_TEST_CLIPBOARD === '1') {
    await t.test('paste rich text and unmodified Markdown from the reader and Raw tabs', async () => {
      const target = await context.newPage();
      await target.setContent('<textarea></textarea><div contenteditable="true"></div>');
      await target.evaluate(() => {
        document.addEventListener('paste', ({ clipboardData }) => {
          window.pasted = Object.fromEntries(clipboardData.types.map((type) => [type, clipboardData.getData(type)]));
        });
      });
      const paste = process.platform === 'darwin' ? 'Meta+v' : 'Control+v';
      async function verify(page, url) {
        for (const rich of [true, false]) {
          if (!rich) await page.getByRole('button', { name: '顯示原文' }).click();
          await copy(page, rich);
          await target.bringToFront();
          const plain = target.locator('textarea');
          await plain.fill('');
          await plain.press(paste);
          assert.equal(await plain.inputValue(), markdown);
          const editor = target.locator('[contenteditable]');
          // Clearing text alone can leave an empty heading at the insertion point.
          await editor.evaluate((element) => element.replaceChildren());
          await editor.press(paste);
          const data = await target.evaluate(() => window.pasted);
          assert.equal(data['text/plain'], markdown);
          if (rich) {
            checkRichText(data['text/html'], url);
            assert.equal(await editor.locator('h1').textContent(), 'Reading list');
            assert.equal(await editor.locator('strong').textContent(), '閱讀筆記');
          } else {
            assert.deepEqual(data, { 'text/plain': markdown });
            assert.equal(await editor.locator('h1, strong').count(), 0);
          }
        }
      }
      await input('autoConvert').check();
      await select('dark');
      const raw = await context.newPage();
      await raw.goto(files + 'typed.md?token=secret');
      await raw.locator('html[data-theme="dark"] h1').waitFor();
      const [reader] = await Promise.all([context.waitForEvent('page'), raw.getByText('另開閱讀器').click()]);
      await theme(reader, 'dark');
      await verify(reader, files + 'typed.md');
      await reader.close();
      await verify(raw, files + 'typed.md');
      const http = files.replace('https:', 'http:');
      await raw.goto(http + 'plain.md?token=secret');
      await verify(raw, http + 'plain.md');
      await raw.close();
      // With no source URL, Chromium would turn relative links and images
      // into chrome-extension:// links while writing the HTML.
      const note = '[Local](notes.md) ![Cover](cover.png) [Web](https://example.org/?rev=1)';
      const [local] = await Promise.all([
        context.waitForEvent('page'),
        options.evaluate((markdown) => chrome.runtime.sendMessage({
          type: 'open', data: { name: 'notes.md', markdown },
        }), note),
      ]);
      await copy(local, true);
      await target.bringToFront();
      await target.locator('textarea').press(paste);
      const pasted = await target.evaluate(() => window.pasted);
      assert.equal(pasted['text/plain'], note);
      assert.doesNotMatch(pasted['text/html'], /-extension:|notes\.md|cover\.png/);
      assert.match(pasted['text/html'], /Local.*Cover.*https:\/\/example.org\/\?rev=1/);
      await local.close();
      await target.close();
    });
  }

  await t.test('Issue, comment and pull request actions use their own original Markdown', async () => {
    const page = await context.newPage();
    const issue = {
      id: 'item', url: repo + '/issues/1', title: 'Test issue', body: '# The issue',
      conversation: { entries: [{ comment: { databaseId: 17, id: 'comment', body: '# A reply' } }] },
    };
    const payload = { issueViewerRoute: { data: { repository: { issue } } } };
    await page.route(issue.url, (route) => route.fulfill({ contentType: 'text/html', body:
      '<react-app><script type="application/json" data-target="react-app.embeddedData">' +
      JSON.stringify({ payload }) + '</script></react-app>' +
      '<div data-testid="issue-body"><button aria-haspopup="menu">Menu</button></div>' +
      '<div id="issuecomment-17"><button aria-haspopup="true">Menu</button></div>',
    }));
    await page.goto(issue.url);
    const buttons = page.locator('.mhtml-pretty');
    const check = async (button, expected) => {
      const [reader] = await Promise.all([context.waitForEvent('page'), button.click()]);
      await reader.locator('#download:enabled').waitFor();
      assert.equal(await reader.locator('#source').textContent(), expected);
      await reader.close();
    };
    await check(buttons.nth(0), '# The issue');
    await check(buttons.nth(1), '# A reply');
    await page.evaluate(() => {
      history.pushState({}, '', '/example/demo/pull/2');
      document.body.innerHTML = '<div class="timeline-comment-actions"><details><summary>Menu</summary>' +
        '<clipboard-copy data-dd-action-name="pr.description.copy_markdown" value="# Pull request"></clipboard-copy>' +
        '</details></div>';
    });
    await check(buttons, '# Pull request');
    await page.close();
  });

  await t.test('Gist puts one button to the left of each Markdown Raw action, including after navigation', async () => {
    const page = await context.newPage();
    await page.goto(gist);
    const buttons = page.locator('.mhtml-pretty');
    await buttons.first().waitFor();
    assert.equal(await buttons.count(), 1);
    assert.deepEqual(await buttons.first().evaluate((b) => [b.textContent, b.nextElementSibling.textContent]), ['美化版', 'Raw']);
    await page.locator('a').last().evaluate((a) => { a.href = a.href.replace('other.js', 'more.md'); });
    await buttons.nth(1).waitFor();
    await page.locator('a').first().evaluate((a) => { a.href = a.href.replace('file.md', 'file.js'); });
    await buttons.nth(1).waitFor({ state: 'detached' });
    assert.equal(await buttons.count(), 1);
    assert.equal(await buttons.first().evaluate((b) => b.nextElementSibling.pathname.split('/').pop()), 'more.md');
    // Extension service-worker requests are separate from page routing.
    await worker.evaluate(() => {
      const fetchResource = globalThis.fetch;
      globalThis.fetch = async (url, options) => {
        if (url.startsWith('chrome-extension://')) return fetchResource(url, options);
        if (url !== 'https://gist.githubusercontent.com/example/aa11/raw/abc/more.md') throw new Error('Unexpected Gist URL');
        return Object.defineProperty(new Response('# Second Gist file'), 'url', { value: url });
      };
    });
    const [reader] = await Promise.all([context.waitForEvent('page'), buttons.click()]);
    await reader.frameLocator('iframe').getByText('Second Gist file', { exact: true }).waitFor();
    assert.equal(await reader.locator('#filename').textContent(), 'more.md');
    await reader.close();
    await page.close();
  });
});
