// Exercise Safari's packaged reader on WebKit. Only the browser extension
// APIs are simulated. Conversion uses the packaged WebAssembly module.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { webkit } from 'playwright';
import { createConverter } from '../../site/src/assets/js/converter.js';
import { defaults, renderRequest } from '../src/settings.js';

const dist = new URL('../dist/safari/', import.meta.url);
const convert = createConverter(new WebAssembly.Module(readFileSync(new URL('mhtml.wasm', dist))));

test('WebKit keeps extension interactions working and document scripts disabled across themes', async (t) => {
  const browser = await webkit.launch();
  t.after(() => browser.close());
  const page = await browser.newPage();
  page.setDefaultTimeout(7000);
  await page.exposeFunction('render', ({ source, options }) => convert(renderRequest(source, options)));
  await page.addInitScript((defaults) => {
    const source = { name: 'books.md', markdown: '# Books\n\n| Book |\n| --- |\n| Z |\n| A |' };
    const listeners = new Set();
    window.browser = {
      tabs: { getCurrent: async () => ({ id: 1 }) },
      runtime: {
        getURL: (file) => 'safari-web-extension://test/' + file,
        sendMessage: async ({ data }) => ({ result: await window.render(data) }),
      },
      storage: {
        session: { get: async () => ({ 'document:1': source }) },
        local: {
          get: async () => ({ ...defaults }),
          set: async (change) => {
            Object.assign(defaults, change);
            for (const fn of listeners) fn({ theme: { newValue: defaults.theme } }, 'local');
          },
        },
        onChanged: { addListener: (fn) => listeners.add(fn), removeListener: (fn) => listeners.delete(fn) },
      },
    };
  }, defaults);
  await page.goto(new URL('reader.html', dist).href);
  const frame = page.frameLocator('iframe');
  const first = frame.locator('tbody td').first();
  await frame.locator('.th-sort').first().click();
  assert.equal(await first.textContent(), 'A');
  await page.getByRole('button', { name: '上一個主題' }).click();
  await frame.locator('html[data-theme="night-market"]').waitFor();
  await page.getByRole('combobox', { name: '閱讀主題' }).selectOption('airmail');
  await frame.locator('.air-cover').waitFor();
  assert.equal(await first.textContent(), 'A');
  await frame.locator('.th-sort').first().click();
  assert.equal(await first.textContent(), 'Z');

  // Check the actual policy after the preview has replaced the initial DOM.
  const policy = await page.evaluate(() => {
    const doc = document.querySelector('iframe').contentDocument;
    const marker = doc.createElement('script');
    marker.textContent = 'document.body.dataset.scriptRan = "yes"';
    doc.head.append(marker);
    return { sandbox: doc.defaultView.frameElement.hasAttribute('sandbox'), ran: !!doc.body.dataset.scriptRan };
  });
  assert.deepEqual(policy, { sandbox: true, ran: false });
});
