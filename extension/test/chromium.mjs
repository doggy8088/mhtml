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
  '# Reading list', '', '## Books', '', '[Next](next.md)', '',
  '| Book | Rank |', '| --- | --- |', '| Z | 2 |', '| A | 1 |', '',
  'Price $x^2$ and "text" ...', '',
  '~~~rust', 'let x = 1;', '~~~', '',
  '~~~mermaid', 'flowchart LR', '  A --> B', '~~~', '',
  '<script>document.body.remove()</script>', '<img onerror="bad()" alt="empty">',
].join('\n');
const gist = 'https://gist.github.com/example/aa11';
const repo = 'https://github.com/example/demo';
const files = 'https://files.example.org/docs/';
const sandbox = "default-src 'none'; style-src 'unsafe-inline'; sandbox";

async function serve(route) {
  const { origin, pathname } = new URL(route.request().url());
  if (origin === 'https://files.example.org' || pathname.includes('/raw/')) {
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
