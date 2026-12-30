// The browser build must produce the page the command line does.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync } from 'node:fs';
import { test } from 'node:test';
import { ConversionError, createConverter, createConverterLoader } from '../src/assets/js/converter.js';
import { MHTML, ROOT, THEMES, WASM } from '../paths.mjs';

const module = new WebAssembly.Module(readFileSync(WASM));
const convert = createConverter(module);
const documents = ['examples', 'site/content'].flatMap((dir) =>
  readdirSync(`${ROOT}/${dir}`).filter((name) => name.endsWith('.md')).map((name) => `${dir}/${name}`));

test('the shared loader retries a failed fetch and compiles once for concurrent callers', async (t) => {
  const stub = t.mock.method(globalThis, 'fetch', async () => new Response(null, { status: 503 }));
  const load = createConverterLoader('mhtml.wasm');
  await assert.rejects(load(), /503/);
  stub.mock.mockImplementation(async () => new Response(readFileSync(WASM)));
  const [first, second] = await Promise.all([load(), load()]);
  assert.equal(first, second);
  assert.equal(await load(), first);
  assert.equal(stub.mock.callCount(), 2);
});

// These are colored differently in the browser (see "Website" in the README), so
// the comparison treats them as plain text.
const sameColors = (markdown) => markdown.replace(/^(\s*`{3,}) ?(js|mjs|cjs|jsx|javascript|powershell|ps1|qml)\b.*$/gm, '$1text');

function cli(markdown, ...args) {
  return execFileSync(MHTML, ['-', '-', '--no-config', ...args], { input: markdown, encoding: 'utf8', maxBuffer: 1 << 26 });
}

for (const path of [...documents, 'README.md', 'README.en.md', 'CHANGELOG.md', 'extension/PRIVACY.md']) {
  test(`${path} matches the command line in every theme`, () => {
    const markdown = sameColors(readFileSync(`${ROOT}/${path}`, 'utf8'));
    for (const theme of THEMES) {
      const { html } = convert({ markdown, theme, fallbackTitle: 'Markdown' });
      assert.ok(html === cli(markdown, '--theme', theme), `${path} differs in ${theme}`);
    }
  });
}

test('the table of contents option matches --toc', () => {
  const markdown = '# A\n\n## B\n\n## C\n';
  const { html } = convert({ markdown, theme: 'auto', toc: true, tocTitle: '目錄', fallbackTitle: 'Markdown' });
  assert.equal(html, cli(markdown, '--toc', '--toc-title', '目錄'));
});

test('browser display preferences match their command-line flags', () => {
  const markdown = '# Read\n\n"Hello" -- $x$...\n\n[Read](example.md)\n\n```rust\nlet x = 1;\n```\n\n```mermaid\ngraph LR; A-->B\n```';
  const base = 'https://example.org/docs/';
  for (const [options, args] of [
    [
      { enhance: false, highlight: false, mermaid: false, math: false, smartPunctuation: true },
      ['--no-enhance', '--no-highlight', '--no-mermaid', '--no-math', '--smart-punctuation'],
    ],
    [
      { lang: 'zh-TW', width: '80ch', accent: '#e11d48', font: 'Georgia, serif', fontSize: '18px' },
      ['--lang', 'zh-TW', '--width', '80ch', '--accent', '#e11d48', '--font', 'Georgia, serif', '--font-size', '18px'],
    ],
    [{ defaultStyle: false }, ['--no-default-style']],
    [{ contentOnly: true }, ['--content-only']],
    [{ title: '自訂標題' }, ['--title', '自訂標題']],
  ]) {
    const { html } = convert({ markdown, theme: 'auto', base, ...options });
    assert.ok(html === cli(markdown, '--base', base, ...args), args.join(' '));
  }
});

test('title and warnings are reported', () => {
  const { title, warnings } = convert({ markdown: '**標籤：**內容', theme: 'auto', fallbackTitle: '未命名' });
  assert.equal(title, '未命名');
  assert.equal(warnings.length, 1);
  assert.equal(warnings[0].line, 1);
});

test('odd input is converted, not refused', () => {
  for (const markdown of ['', '\0', '\ud800', '|'.repeat(5000), '> '.repeat(2000), '['.repeat(5000)]) {
    assert.match(convert({ markdown, theme: 'light' }).html, /^<!doctype html>/);
  }
});

test('failures are errors, and the next conversion works', () => {
  assert.throws(() => convert({ markdown: 'x', theme: 'nope' }), ConversionError);
  assert.match(convert({ markdown: '# ok', theme: 'dark' }).html, /ok/);
});

test('memory is freed between conversions', () => {
  // The converter keeps its instance to itself, so catch it on creation.
  const { Instance } = WebAssembly;
  let memory;
  WebAssembly.Instance = function (...args) {
    const instance = new Instance(...args);
    memory = instance.exports.memory;
    return instance;
  };
  try {
    const convert = createConverter(module);
    const markdown = '# x\n\n```mermaid\ngraph TD; A-->B\n```\n'; // about 2 MB of HTML each
    for (let i = 0; i < 5; i++) convert({ markdown, theme: 'light' });
    const settled = memory.buffer.byteLength;
    for (let i = 0; i < 30; i++) convert({ markdown, theme: 'light' });
    assert.equal(memory.buffer.byteLength, settled);
  } finally {
    WebAssembly.Instance = Instance;
  }
});
