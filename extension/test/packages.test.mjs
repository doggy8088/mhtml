import assert from 'node:assert/strict';
import { readFileSync, statSync } from 'node:fs';
import { test } from 'node:test';
import { createConverter } from '../../site/src/assets/js/converter.js';
import { ROOT, THEMES, WASM } from '../../site/paths.mjs';
import { defaults, renderRequest } from '../src/settings.js';

const version = readFileSync(ROOT + '/Cargo.toml', 'utf8').match(/^version = "(.+)"/m)[1];
const wasm = readFileSync(WASM);

for (const browser of ['chrome', 'edge', 'firefox', 'safari']) {
  test(browser + ' includes working entry points and the shared local converter', () => {
    const dir = ROOT + '/extension/dist/' + browser + '/';
    const manifest = JSON.parse(readFileSync(dir + 'manifest.json'));
    assert.equal(manifest.version, version);
    assert.equal(manifest.manifest_version, 3);
    assert.deepEqual(manifest.permissions, ['storage']);
    assert.equal(manifest.host_permissions, undefined);
    assert.equal(manifest.web_accessible_resources, undefined);
    assert.match(manifest.content_security_policy.extension_pages, /script-src 'self' 'wasm-unsafe-eval';/);
    const background = manifest.background;
    if (browser === 'firefox') {
      assert.ok(manifest.browser_specific_settings.gecko.id);
      assert.equal(background.service_worker, undefined);
    } else assert.equal(background.service_worker, 'background.js');
    if (browser === 'firefox' || browser === 'safari') assert.deepEqual(background.scripts, ['background.js']);
    const files = [
      manifest.options_ui.page, 'reader.html', 'background.js', ...Object.values(manifest.icons),
      ...manifest.content_scripts.flatMap(({ js, css }) => [...js, ...css]),
    ];
    for (const html of [manifest.options_ui.page, 'reader.html']) {
      const page = readFileSync(dir + html, 'utf8');
      for (const [, file] of page.matchAll(/(?:src|href)="([^"]+)"/g)) files.push(file);
      assert.doesNotMatch(page, /<script(?! src)|\son\w+=/);
    }
    for (const file of files) assert.ok(statSync(dir + file).size, file);
    assert.ok(readFileSync(dir + 'mhtml.wasm').equals(wasm));
    const art = readFileSync(dir + 'art.css', 'utf8');
    for (const name of ['air-label', 'air-stamp', 'air-plane', 'tiles', 'nm-lanterns', 'nm-stalls']) {
      assert.ok(art.includes('--' + name + ': url("data:image/svg+xml,'), name);
    }
  });
}

test('the browser renders the sample in each bundled theme and rejects unsafe options', () => {
  const convert = createConverter(new WebAssembly.Module(wasm));
  const markdown = readFileSync(ROOT + '/extension/src/sample.md', 'utf8');
  for (const theme of THEMES) {
    const request = renderRequest({ markdown, name: 'sample.md' }, { ...defaults, theme, toc: true });
    const { title, html } = convert(request);
    assert.equal(title, '週末讀書會');
    for (const expected of ['data-theme="' + theme + '"', '目錄', 'mhtml-mermaid-runtime', 'mhtml-enhance-js', '<math']) {
      assert.ok(html.includes(expected), expected + ' missing for ' + theme);
    }
    assert.throws(() => convert({ ...request, unsafeHtml: true }), /unsafeHtml/);
  }
});
