import assert from 'node:assert/strict';
import { test } from 'node:test';
import { THEMES } from '../../site/paths.mjs';
import { defaults, isMarkdownDocument, preferences, renderRequest, sourceBase, sourceName, sourceURL } from '../src/settings.js';

test('only HTTP(S) .md files with the two requested MIME types are automatic', () => {
  const url = 'https://example.org/files/One.Md?download=1#start';
  assert.ok(isMarkdownDocument(url, 'text/plain'));
  assert.ok(isMarkdownDocument(url, 'Text/Markdown; charset=UTF-8'));
  assert.ok(isMarkdownDocument('http://example.org/one.md', 'text/plain; charset=utf-8'));
  for (const mime of ['text/html', 'text/x-markdown', 'application/json', 'application/octet-stream', '']) {
    assert.equal(isMarkdownDocument(url, mime), false);
  }
  for (const path of ['a.txt?name=.md', 'a.md.txt', 'a.md/', 'a.mdx', 'a.markdown', 'a.html#x.md']) {
    assert.equal(isMarkdownDocument('https://example.org/' + path, 'text/plain'), false);
  }
  assert.equal(isMarkdownDocument('file:///tmp/one.md', 'text/plain'), false);
});

test('preferences accept only known keys and types and use existing themes', () => {
  assert.equal(defaults.autoConvert, false);
  for (const theme of THEMES) assert.equal(preferences({ theme }, THEMES).theme, theme);
  assert.deepEqual(preferences({ theme: 'extra', enhance: 'false', unsafeHtml: true }, THEMES), defaults);
  assert.equal(preferences({ math: false }, THEMES).math, false);
});

test('keep Markdown intact, use a decoded title, and omit credentials from the base URL', () => {
  const url = 'https://name:password@example.org/sub/%E7%AD%86%E8%A8%98.md?token=private#x';
  const source = { name: sourceName(url), markdown: '# Example\n\0Text', base: url };
  const request = renderRequest(source, { ...defaults, autoConvert: true, accent: '#fedcba', toc: true });
  assert.equal(sourceURL(url), 'https://example.org/sub/%E7%AD%86%E8%A8%98.md');
  assert.equal(request.markdown, source.markdown);
  assert.equal(request.base, 'https://example.org/sub/');
  assert.equal(request.fallbackTitle, '筆記');
  assert.equal(request.accent, '#fedcba');
  assert.equal(request.toc, true);
  assert.ok(!('autoConvert' in request));
  assert.ok(!('fontSize' in request));
  assert.equal(sourceName('https://example.org/a%zz.md'), 'a%zz.md');
  assert.throws(() => sourceBase('file:///local/file.md'));
});
