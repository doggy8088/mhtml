// Checks the built pages: nothing missing, nothing left over, nothing foreign.
import assert from 'node:assert/strict';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { test } from 'node:test';
import en from '../locales/en.mjs';
import zh from '../locales/zh-TW.mjs';
import { DIST, ORIGIN, ROOT, THEMES } from '../paths.mjs';
import { fileName } from '../src/assets/js/files.js';

const pages = { 'index.html': zh, 'en/index.html': en };
const read = (file) => readFileSync(`${DIST}/${file}`, 'utf8');
const attributes = (html, name) => [...html.matchAll(new RegExp(`\\s${name}="([^"]*)"`, 'g'))].map((match) => match[1]);

for (const [file, text] of Object.entries(pages)) {
  const html = read(file);

  test(`${file}: every local file and #part it links to exists`, () => {
    const ids = new Set(attributes(html, 'id'));
    for (const link of [...attributes(html, 'href'), ...attributes(html, 'src')]) {
      if (link.startsWith('#')) assert.ok(ids.has(link.slice(1)), link);
      else if (link.startsWith('/')) {
        const path = link.replace(/\?.*$/, '');
        assert.ok(existsSync(DIST + (path.endsWith('/') ? `${path}index.html` : path)), link);
      } else assert.match(link, /^https:\/\//);
    }
  });

  test(`${file}: pictures have a description and their real size`, () => {
    const pictures = [...html.matchAll(/<img class="picture"[^>]*>/g)].map(([tag]) => tag);
    assert.equal(pictures.length, 2);
    for (const picture of pictures) {
      const [src, alt, width, height] = ['src', 'alt', 'width', 'height'].map((name) => attributes(picture, name)[0]);
      assert.ok(alt.length > 10, src);
      // A WebP with transparency keeps its size, minus one, in two 24-bit numbers.
      const webp = readFileSync(DIST + src.replace(/\?.*/, ''));
      assert.equal(webp.toString('latin1', 12, 16), 'VP8X', src);
      assert.deepEqual([webp.readUIntLE(24, 3) + 1, webp.readUIntLE(27, 3) + 1], [Number(width), Number(height)], src);
    }
  });

  test(`${file}: loads nothing from other sites`, () => {
    const loaded = [...html.matchAll(/<(?:script|img|iframe)[^>]*\ssrc="([^"]*)"|<link rel="(?:stylesheet|preload|icon|manifest)"[^>]*href="([^"]*)"/g)];
    assert.ok(loaded.length > 5);
    for (const [, src, href] of loaded) assert.match(src ?? href, /^\//);
  });

  test(`${file}: head describes the page`, () => {
    assert.ok(html.includes(`<html lang="${text.lang}">`));
    assert.ok(html.includes(`<link rel="canonical" href="${ORIGIN}${text.path}">`));
    const data = JSON.parse(html.match(/<script type="application\/ld\+json">(.*?)<\/script>/s)[1]);
    assert.equal(data.url, ORIGIN + text.path);
    const [image] = html.match(/(?<=og:image" content=")[^"]+/);
    const png = readFileSync(DIST + new URL(image).pathname);
    assert.deepEqual([png.readUInt32BE(16), png.readUInt32BE(20)], [1200, 630]);
    assert.equal(html.match(/<h1/g).length, 2, 'one for the page, one for the dialog');
  });

  test(`${file}: the script finds every element it uses`, () => {
    const ids = new Set(attributes(html, 'id'));
    for (const script of readdirSync(`${DIST}/assets/js`)) {
      const code = read(`assets/js/${script}`);
      for (const [, id] of code.matchAll(/(?:getElementById|\$)\('([\w-]+)'\)/g)) assert.ok(ids.has(id), `${script}: ${id}`);
      for (const [, key] of code.matchAll(/strings\.(\w+)/g)) assert.ok(key in text.strings, `${script}: ${key}`);
    }
  });

  test(`${file}: the skill it tells agents to install is in this repository`, () => {
    const [, repository, name] = html.match(/npx skills add (\S+) <span>--skill ([\w-]+)/);
    const path = `skills/${name}/SKILL.md`;
    assert.match(readFileSync(`${ROOT}/${path}`, 'utf8'), new RegExp(`^---\nname: ${name}\n`));
    assert.ok(attributes(html, 'href').includes(`https://github.com/${repository}/blob/main/${path}`));
  });

  test(`${file}: no template leftovers`, () => assert.doesNotMatch(html, /\{\{|undefined/));
}

test('the extension homepage links directly to a static privacy policy', () => {
  for (const file of Object.keys(pages)) assert.ok(attributes(read(file), 'href').includes('/extension/'));
  const home = read('extension/index.html');
  const policy = read('extension/privacy/index.html');
  assert.ok(attributes(home, 'href').includes('./privacy/'));
  assert.deepEqual(attributes(home, 'src').sort(), ['./options.png', './reader.png']);
  for (const src of attributes(home, 'src')) assert.ok(existsSync(DIST + '/extension/' + src), src);
  for (const html of [home, policy]) {
    assert.match(html, /<html lang="zh-TW"/);
    assert.match(html, /<h1 [^>]*>mhtml/);
    assert.doesNotMatch(html, /<script|<iframe|<form|\ssrc="https?:/);
    assert.ok(attributes(html, 'href').includes('https://github.com/doggy8088/mhtml/issues'));
  }
  assert.match(policy, /隱私權政策/);
  assert.ok(attributes(policy, 'href').includes('https://developer.chrome.com/docs/webstore/program-policies/limited-use'));
});

test('both languages have the same script texts, with the same blanks', () => {
  const blanks = (text) => [...text.matchAll(/\{\w+\}/g)].map(String).sort();
  assert.deepEqual(Object.keys(zh.strings), Object.keys(en.strings));
  for (const key in zh.strings) assert.deepEqual(blanks(zh.strings[key]), blanks(en.strings[key]), key);
});

test('there is a demo page for every theme and language', () => {
  for (const theme of THEMES) for (const code of ['zh-TW', 'en']) assert.match(read(`demo/${code}-${theme}.html`), new RegExp(`data-theme="${theme}"`));
});

test('scripts, styles and the converter share one address key, so versions never mix', () => {
  const files = ['index.html', 'en/index.html', ...readdirSync(`${DIST}/assets/js`).map((name) => `assets/js/${name}`)];
  const all = files.map(read).join('\n');
  const keys = [...all.matchAll(/(?:\.js|\.css|\.wasm)\?v=(\w*)/g)].map((match) => match[1]);
  assert.match(keys[0], /^[0-9a-f]{10}$/);
  assert.equal(new Set(keys).size, 1);
  assert.doesNotMatch(all, /(?:from |URL\()'[^']+\.(?:js|wasm)'/);
});

test('download names are safe', () => {
  assert.equal(fileName('a/b: 報告 "x"'), 'a-b-報告-x.html');
  assert.equal(fileName('...'), 'mhtml.html');
  assert.equal(fileName('../../etc'), 'etc.html');
  assert.equal(fileName(''), 'mhtml.html');
});
