// Build a local handoff for the store. Never upload or read publisher credentials.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, posix } from 'node:path';
import { DIST, MHTML, ORIGIN, READER_IMAGES, ROOT } from '../../site/paths.mjs';

process.chdir(ROOT);
const chrome = 'extension/dist/chrome';
const manifest = JSON.parse(readFileSync(chrome + '/manifest.json', 'utf8'));
const { name, description, version } = manifest;
const listing = readFileSync('CHROMEWEBSTORE.md', 'utf8').replaceAll('\r\n', '\n');
const target = 'target/chrome-web-store';
const out = target + '/' + version;
const upload = 'mhtml-chrome-' + version + '.zip';
const kit = 'mhtml-' + version + '-cws-kit.zip';
const contents = [];
function add(path, data) {
  const file = out + '/' + path;
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, data);
  contents.push(version + '/' + path);
}

// Pass individual approved files to zip. Neither archive includes unlisted
// files left behind by previous builds, local tools or the operating system.
function zip(cwd, entries) {
  return execFileSync('zip', ['-qX', '-', ...entries], { cwd, maxBuffer: 32 * 1024 * 1024 });
}

const files = [
  'manifest.json', 'background.js', 'github.js', 'github.css', 'raw.js', 'art.css',
  'reader.js', 'reader.html', 'options.js', 'options.html', 'ui.css', 'mhtml.wasm',
  'LICENSE', 'LICENSE-ondine', 'icons/logo.svg',
  ...[16, 32, 48, 128].map((size) => 'icons/icon-' + size + '.png'),
  ...['schibsted-grotesk', 'spline-sans-mono'].flatMap((font) =>
    ['fonts/' + font + '.woff2', 'fonts/' + font + '-LICENSE.txt']),
].sort();

assert.ok(name.length <= 75 && description.length <= 132, 'Check the CWS metadata limits');
for (const field of [name, description, upload]) {
  assert.ok(listing.includes(field), 'Update CHROMEWEBSTORE.md for ' + field);
}
assert.deepEqual(manifest.permissions, ['storage']);
assert.equal(manifest.host_permissions, undefined);
assert.deepEqual(manifest.content_scripts.flatMap(({ matches }) => matches).sort(), [
  'https://gist.github.com/*', 'https://github.com/*',
  '*://*/*.md*', '*://*/*.MD*', '*://*/*.Md*', '*://*/*.mD*',
].sort(), 'Revisit the website access justification in CHROMEWEBSTORE.md');
for (const file of [
  manifest.background.service_worker, manifest.options_ui.page, ...Object.values(manifest.icons),
  ...manifest.content_scripts.flatMap(({ js, css }) => [...js, ...css]),
]) assert.ok(files.includes(file), 'Missing from CWS archive: ' + file);

function png(path, width, height, alpha) {
  const data = readFileSync(path);
  assert.equal(data.toString('hex', 0, 8), '89504e470d0a1a0a', path);
  assert.deepEqual([data.readUInt32BE(16), data.readUInt32BE(20)], [width, height], path);
  if (alpha !== undefined) assert.deepEqual([data[24], data[25]], [8, alpha ? 6 : 2], path);
  return data;
}
for (const [size, file] of Object.entries(manifest.icons)) png(chrome + '/' + file, +size, +size);

const links = new Map([
  ['site/src/extension.html', 'public/extension/index.html'],
  ['extension/PRIVACY.md', 'public/extension/privacy/index.html'],
]);
const artwork = { 'icon-128.png': [128, 128, true], 'promo-440.png': [440, 280, false], 'promo-1400.png': [1400, 560, false] };
const images = new Set();
for (const [, file, source] of listing.matchAll(/\[([\w-]+\.png)\]\(((?:extension\/cws\/images|docs)\/[\w-]+\.png)\)/g)) {
  assert.ok(!images.has(file), file);
  images.add(file);
  const data = png(source, ...(artwork[file] ?? [1280, 800, false]));
  if (file === 'icon-128.png') assert.ok(data.equals(readFileSync(chrome + '/' + manifest.icons[128])));
  links.set(source, 'graphics/' + file);
  add('graphics/' + file, data);
}
for (const file of Object.keys(artwork)) assert.ok(images.has(file), file);
assert.equal(images.size, 8, 'Expected three graphics and five screenshots');

const fieldNames = {
  '詳細說明': 'description', '擴充功能首頁': 'homepage', '支援網址': 'support',
  '隱私權政策網址': 'privacy-policy', '單一用途': 'single-purpose',
  'storage 權限理由': 'storage', '網站存取理由': 'host-access', '遠端程式碼說明': 'remote-code',
  '測試步驟': 'test-instructions', '版本說明': 'release-notes',
};
const fields = { name, summary: description };
for (const [, title, text] of listing.matchAll(/^### (.+)\n\n```text\n([\s\S]*?)\n```$/gm)) {
  const key = fieldNames[title];
  assert.ok(key && !fields[key] && text.trim(), title);
  fields[key] = text;
}
for (const key of Object.values(fieldNames)) assert.ok(fields[key], 'Missing field: ' + key);
assert.equal(fields.homepage, ORIGIN + '/extension/');
assert.equal(fields['privacy-policy'], fields.homepage + 'privacy/');
for (const [key, text] of Object.entries(fields)) add('fields/' + key + '.txt', text);

// The extracted previews share the site's styles and header. Resolve their
// links on disk, leaving just the brand and online playground on the website.
const pages = ['extension/index.html', 'extension/privacy/index.html'];
const assets = [
  'favicon.ico', 'favicon.svg', 'icons/icon-32.png', 'icons/apple-touch-icon.png',
  'assets/site.css', 'assets/js/header.js', 'assets/images/inside.webp',
  ...files.filter((file) => file.startsWith('fonts/')).map((file) => 'assets/' + file),
  ...Object.keys(READER_IMAGES).map((file) => 'extension/' + file),
];
for (const file of assets) add('public/' + file, readFileSync(DIST + '/' + file));
for (const page of pages) {
  const html = readFileSync(DIST + '/' + page, 'utf8')
    .replace(/<link rel="(?:manifest|preload)"[^>]*>\n/g, '')
    .replace(/(href|src)="\/([^"]*)"/g, (_, attr, path) => {
      const [, name, suffix] = path.match(/^([^?#]*)(.*)$/);
      if (name === '' && attr === 'href') return `href="${ORIGIN}/${suffix}"`;
      const file = name.endsWith('/') ? name + 'index.html' : name;
      assert.ok(pages.includes(file) || assets.includes(file), 'Missing offline resource: ' + file);
      return `${attr}="${posix.relative(posix.dirname(page), file)}${suffix}"`;
    });
  add('public/' + page, html);
}

const sheet = listing.replace(/\]\(([^)]+)\)/g, (link, path) => links.has(path) ? '](' + links.get(path) + ')' : link)
  .replace('`' + upload + '`', '[' + upload + '](' + upload + ')')
  .replace('\n* * *', '\n[檢查套件內容](package-contents.txt) · [開啟各欄純文字檔](fields/)\n\n* * *');
add('CHROMEWEBSTORE.md', sheet);
const preview = sheet.replace(/\[([\w-]+\.png)\]\((graphics\/[^)]+)\)/g, '[![]($2)$1]($2)');
add('index.html', execFileSync(MHTML, [
  '-', '-', '--no-config', '--check', '--lang', 'zh-TW', '--no-highlight',
  '--toc', '--toc-title', '填表目錄', '--css', 'extension/cws/form.css',
], { input: preview }));

add('package-contents.txt', files.join('\n') + '\n');
add(upload, zip(chrome, files));
execFileSync('unzip', ['-tq', out + '/' + upload]);
assert.deepEqual(execFileSync('unzip', ['-Z1', out + '/' + upload], { encoding: 'utf8' }).trim().split('\n'), files);
writeFileSync(target + '/' + kit, zip(target, contents));
execFileSync('unzip', ['-tq', target + '/' + kit]);
console.log('Upload only:', out + '/' + upload, '(' + files.length + ' files)');
console.log('Store listing:', out + '/index.html');
console.log('Complete handoff:', target + '/' + kit);
