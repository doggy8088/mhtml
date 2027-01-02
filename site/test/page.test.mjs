// Checks the built pages: nothing missing, nothing left over, nothing foreign.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { test } from 'node:test';
import en from '../locales/en.mjs';
import zh from '../locales/zh-TW.mjs';
import { DIST, MHTML, ORIGIN, QUICKLOOK_IMAGES, READER_IMAGES, ROOT, THEMES } from '../paths.mjs';
import { fileName } from '../src/assets/js/files.js';

const pages = { 'index.html': zh, 'en/index.html': en };
const extensionPages = ['extension/index.html', 'extension/privacy/index.html'];
const quicklookPages = ['quicklook/index.html', 'en/quicklook/index.html'];
const read = (file) => readFileSync(`${DIST}/${file}`, 'utf8');
const attributes = (html, name) => [...html.matchAll(new RegExp(`\\s${name}="([^"]*)"`, 'g'))].map((match) => match[1]);

for (const file of [...Object.keys(pages), ...extensionPages, ...quicklookPages]) {
  const html = read(file);

  test(`${file}: every local file and #part it links to exists`, () => {
    const ids = attributes(html, 'id');
    assert.equal(new Set(ids).size, ids.length, 'duplicate element id');
    for (const id of [...attributes(html, 'aria-controls'), ...attributes(html, 'aria-labelledby')]) {
      assert.ok(ids.includes(id), id);
    }
    for (const link of [...attributes(html, 'href'), ...attributes(html, 'src')]) {
      const url = new URL(link, `${ORIGIN}/${file}`);
      assert.equal(url.protocol, 'https:', link);
      if (url.origin !== ORIGIN) continue;
      const path = url.pathname.slice(1);
      const target = !path || path.endsWith('/') ? path + 'index.html' : path;
      assert.ok(existsSync(`${DIST}/${target}`), link);
      if (url.hash) assert.ok(attributes(read(target), 'id').includes(decodeURIComponent(url.hash.slice(1))), link);
    }
  });

  test(`${file}: loads nothing from other sites`, () => {
    const loaded = [...html.matchAll(/<(?:script|img|iframe)[^>]*\ssrc="([^"]*)"|<link rel="(?:stylesheet|preload|icon|manifest|apple-touch-icon)"[^>]*href="([^"]*)"/g)];
    assert.ok(loaded.length > 5);
    for (const [, src, href] of loaded) assert.equal(new URL(src ?? href, ORIGIN).origin, ORIGIN);
  });

  test(`${file}: no template leftovers`, () => assert.doesNotMatch(html, /\{\{|undefined/));
}

for (const [file, text] of Object.entries(pages)) {
  const html = read(file);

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
}

test('extension pages share the site layout without loading the playground', () => {
  const home = read('index.html');
  const shared = [
    /<link rel="stylesheet" href="\/assets\/site\.css\?v=\w+">/,
    /<a class="brand".*?<\/a>/,
    /<button [^>]*id="scheme".*?<\/button>/s,
    /<footer class="site-footer">.*?<\/footer>/s,
  ];
  const scripts = (html) => html.match(/<script\b[^>]*>.*?<\/script>/gs);
  const headerScripts = scripts(home).filter((tag) => !tag.includes('type='));
  assert.equal(headerScripts.length, 2);
  for (const file of extensionPages) {
    const html = read(file);
    const path = '/' + file.replace('index.html', '');
    for (const block of shared) assert.ok(html.includes(home.match(block)[0]), String(block));
    assert.deepEqual(scripts(html), headerScripts);
    assert.match(html, /<html lang="zh-Hant-TW">/);
    assert.equal(html.match(/<h1\b/g).length, 1);
    assert.doesNotMatch(html, /<iframe|<form|\.wasm|rel="alternate"/);
    assert.ok(html.includes(`<link rel="canonical" href="${ORIGIN}${path}">`));
    assert.ok(html.includes(`href="${path}" aria-current="page"`));
    assert.ok(read('sitemap.xml').includes(`<loc>${ORIGIN}${path}</loc>`));
    assert.ok(attributes(html, 'href').includes('https://github.com/doggy8088/mhtml/issues'));
  }
});

test('the help page shows the packaged extension screenshots with a keyboard-accessible picker', () => {
  const html = read('extension/index.html');
  const choices = attributes(html, 'aria-controls');
  assert.deepEqual(choices, ['majolica', 'night-market', 'dark']);
  assert.equal(html.match(/<input type="radio"[^>]* checked/g).length, 1);
  for (const name of Object.keys(READER_IMAGES)) {
    const tag = html.match(/<img [^>]+>/g).find((img) => img.includes(`src="./${name}?v=`));
    assert.ok(tag && attributes(tag, 'alt')[0].length > 10, name);
    const png = readFileSync(`${DIST}/extension/${name}`);
    assert.deepEqual(['width', 'height'].map((key) => Number(attributes(tag, key)[0])),
      [png.readUInt32BE(16), png.readUInt32BE(20)]);
    assert.ok(attributes(html, 'href').includes('./' + name));
  }
});

test('the privacy policy is one click away and includes all sections and disclosures', () => {
  for (const file of [...Object.keys(pages), ...extensionPages]) {
    const links = attributes(read(file), 'href');
    assert.ok(links.includes('/extension/'));
    assert.ok(links.includes('/extension/privacy/'));
  }
  const policy = read('extension/privacy/index.html');
  const document = execFileSync(MHTML, [`${ROOT}/extension/PRIVACY.md`, '-', '--no-config', '--content-only'], { encoding: 'utf8' });
  const text = (page) => page.match(/<main\b[^>]*>(.*?)<\/main>/s)[1]
    .replace(/<nav\b.*?<\/nav>/s, '').replace(/<[^>]+>|\s+/g, '');
  assert.equal(text(policy), text(document), 'the site must preserve all policy text');
  const toc = policy.match(/<nav class="toc".*?<\/nav>/s)[0];
  const headings = [...document.matchAll(/<h2 id="([^"]+)"/g)].map(([, id]) => '#' + id);
  assert.deepEqual(attributes(toc, 'href'), headings);
  assert.match(policy, /<table>.*?剪貼簿與下載檔.*?<\/table>/s);
  assert.match(policy, /文件在你的瀏覽器內轉換/);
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
  const files = [...Object.keys(pages), ...extensionPages, ...quicklookPages, ...readdirSync(`${DIST}/assets/js`).map((name) => `assets/js/${name}`)];
  const all = files.map(read).join('\n');
  const keys = [...all.matchAll(/(?:\.js|\.css|\.wasm)\?v=(\w*)/g)].map((match) => match[1]);
  assert.match(keys[0], /^[0-9a-f]{10}$/);
  assert.equal(new Set(keys).size, 1);
  assert.doesNotMatch(all, /(?:from |URL\()'[^']+\.(?:js|wasm)'/);
});

test('quicklook pages are bilingual, share the layout, and reference real PNG screenshots', () => {
  const pkgUrl = 'https://github.com/doggy8088/mhtml/releases/latest/download/mhtml-macos-universal.pkg';
  const pkgSha256Url = `${pkgUrl}.sha256`;
  const home = read('index.html');
  assert.ok(attributes(home, 'href').includes('/quicklook/'));
  assert.ok(attributes(read('en/index.html'), 'href').includes('/en/quicklook/'));
  assert.ok(attributes(home, 'href').includes(pkgUrl));
  assert.ok(attributes(read('en/index.html'), 'href').includes(pkgUrl));
  const scripts = (html) => html.match(/<script\b[^>]*>.*?<\/script>/gs);
  const headerScripts = scripts(home).filter((tag) => !tag.includes('type='));

  for (const [file, lang, other] of [
    ['quicklook/index.html', 'zh-Hant-TW', '/en/quicklook/'],
    ['en/quicklook/index.html', 'en', '/quicklook/'],
  ]) {
    const html = read(file);
    const path = '/' + file.replace('index.html', '');
    assert.deepEqual(scripts(html), headerScripts);
    assert.ok(html.includes(`<html lang="${lang}">`));
    assert.ok(html.includes(`<link rel="canonical" href="${ORIGIN}${path}">`));
    assert.ok(html.includes(`href="${path}" aria-current="page"`));
    assert.ok(attributes(html, 'href').includes(other));
    assert.ok(attributes(html, 'href').includes(pkgUrl));
    assert.ok(attributes(html, 'href').includes(pkgSha256Url));
    assert.ok(read('sitemap.xml').includes(`<loc>${ORIGIN}${path}</loc>`));
    assert.equal(html.match(/<h1\b/g).length, 1);
    for (const name of Object.keys(QUICKLOOK_IMAGES)) {
      const tag = html.match(/<img [^>]+>/g).find((img) => img.includes(`src="/quicklook/${name}?v=`));
      assert.ok(tag && attributes(tag, 'alt')[0].length > 10, `${file}: ${name}`);
      const png = readFileSync(`${DIST}/quicklook/${name}`);
      assert.deepEqual(
        ['width', 'height'].map((key) => Number(attributes(tag, key)[0])),
        [png.readUInt32BE(16), png.readUInt32BE(20)],
        `${file}: ${name}`
      );
    }
  }
});

test('download names are safe', () => {
  assert.equal(fileName('a/b: 報告 "x"'), 'a-b-報告-x.html');
  assert.equal(fileName('...'), 'mhtml.html');
  assert.equal(fileName('../../etc'), 'etc.html');
  assert.equal(fileName(''), 'mhtml.html');
});
