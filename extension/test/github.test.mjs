import assert from 'node:assert/strict';
import { test } from 'node:test';
import { gistRawURL, markdownURL, overviewURL, rawSource } from '../src/github-source.js';

test('GitHub and Gist raw links select Markdown files only', () => {
  for (const link of [
    'https://github.com/example/demo/raw/refs/heads/main/README.md?download=1',
    'https://raw.githubusercontent.com/example/demo/main/docs/README.markdown',
    'https://gist.github.com/example/aa11/raw/deadbeef/some%20file.MD',
    'https://gist.githubusercontent.com/example/aa11/raw/deadbeef/test.mdown',
  ]) assert.ok(markdownURL(link), link);
  for (const link of [
    'https://github.com/example/demo/blob/main/README.md',
    'https://github.com/example/demo/raw/main/source.rs',
    'https://gist.github.com/example/aa11/raw/other.md.txt',
    'https://github.com.example.org/example/demo/raw/main/README.md',
    'http://github.com/example/demo/raw/main/README.md',
    'https://abc@github.com/example/demo/raw/main/README.md',
  ]) assert.equal(markdownURL(link), false, link);
});

test('the background fetch is confined to the current Gist', () => {
  const page = 'https://gist.github.com/example/aa11';
  const raw = page + '/raw/ffff/some%20file.md';
  const file = 'https://gist.githubusercontent.com/example/aa11/raw/ffff/some%20file.md';
  assert.equal(gistRawURL(page, raw), file);
  assert.equal(gistRawURL(page + '/revisions', file), file);
  assert.throws(() => gistRawURL('https://example.org/example/aa11', raw));
  for (const link of [
    page + '/raw/test.txt', raw.replace('aa11', 'aa110'), raw.replace('example', 'other'),
    raw.replace('gist.github.com', 'example.org'), raw.replace('/raw/', '/blob/'),
  ]) assert.throws(() => gistRawURL(page, link));
});

test('a repository tab uses the current commit and safely encodes the selected path', () => {
  const data = {
    codeViewLayoutRoute: { repo: { ownerLogin: 'octo', name: 'demo' } },
    codeViewRepoRoute: {
      refInfo: { currentOid: 'abc011' },
      overview: { overviewFiles: [
        { tabName: 'README', path: '.github/hello #1.md' },
        { tabName: 'License', path: 'LICENSE' },
      ] },
    },
  };
  const home = new URL('https://github.com/octo/demo');
  const raw = 'https://github.com/octo/demo/raw/abc011/.github/hello%20%231.md';
  assert.equal(overviewURL(data, home, 'README'), raw);
  assert.equal(overviewURL(data, new URL(home + '/tree/dev'), 'README'), raw);
  assert.equal(overviewURL(data, new URL(home + '-other'), 'README'), undefined);
  assert.equal(overviewURL(data, home, 'License'), undefined);
  assert.equal(overviewURL(undefined, home, 'README'), undefined);
});

test('refuse authentication pages and HTTP failures instead of converting HTML', async (t) => {
  const url = 'https://github.com/example/demo/raw/main/README.md';
  const stub = t.mock.method(globalThis, 'fetch', async () => new Response('<html>', { headers: { 'content-type': 'text/html' } }));
  await assert.rejects(rawSource(url), /Markdown/);
  stub.mock.mockImplementation(async () => new Response(null, { status: 404 }));
  await assert.rejects(rawSource(url), /404/);
  await assert.rejects(rawSource('https://example.org/README.md'), /Markdown/);
  assert.equal(stub.mock.callCount(), 2);
});
