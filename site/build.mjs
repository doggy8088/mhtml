// Builds the website into site/dist. `make site` compiles what this needs first:
// the mhtml command (demo pages) and the WebAssembly module (the "try it" part).
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import en from './locales/en.mjs';
import zh from './locales/zh-TW.mjs';
import { DIST, MHTML, ORIGIN, QUICKLOOK_IMAGES, READER_IMAGES, ROOT, SITE, THEMES, WASM } from './paths.mjs';

const locales = { 'zh-TW': zh, en };
const version = readFileSync(`${ROOT}/Cargo.toml`, 'utf8').match(/^version = "(.+)"/m)[1];

for (const file of [MHTML, WASM]) {
  if (!existsSync(file)) throw new Error(`${file} is missing; run \`make site\``);
}
const missing = [...new Set([...Object.keys(zh), ...Object.keys(en)])].filter((key) => !(key in zh) || !(key in en));
if (missing.length) throw new Error(`only one language has: ${missing.join(', ')}`);

const escape = (text) => text.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
// JSON inside <script>: `<` must not start a tag there.
const json = (value) => JSON.stringify(value).replaceAll('<', '\\u003c');
const size = (bytes) => (bytes < 1e6 ? `${Math.round(bytes / 1000)} KB` : `${(bytes / 1e6).toFixed(1)} MB`);

function render(template, values) {
  return template.replace(/\{\{(\w+)\}\}/g, (_, key) => {
    if (values[key] === undefined) throw new Error(`the page uses an unknown value: ${key}`);
    return values[key];
  });
}

function mhtml(file, theme) {
  return execFileSync(MHTML, [file, '-', '--no-config', '--theme', theme], { encoding: 'utf8', maxBuffer: 1 << 26 });
}

/** Markdown with its marks set apart from the words, for reading next to the result. */
function highlight(markdown) {
  let fenced = false;
  return escape(markdown).split('\n').map((line) => {
    const fence = line.startsWith('```');
    if (fence) fenced = !fenced;
    if (fenced && !fence) return line;
    const marked = line.replace(/^(?:#+|&gt;)(?= )|\*\*|`+|\||-{3,}/g, '<i>$&</i>');
    return line.startsWith('#') ? `<b>${marked}</b>` : marked;
  }).join('\n');
}

/** How many bytes each part of a generated page takes. */
function anatomy(html) {
  const parts = { style: 0, script: 0, mermaid: 0 };
  for (const [block, tag, attrs] of html.matchAll(/<(style|script)([^>]*)>[\s\S]*?<\/\1>/g)) {
    parts[tag === 'style' ? 'style' : /mermaid/.test(attrs) ? 'mermaid' : 'script'] += Buffer.byteLength(block);
  }
  const total = Buffer.byteLength(html);
  return { ...parts, total, content: total - parts.style - parts.script - parts.mermaid };
}

rmSync(DIST, { recursive: true, force: true });
mkdirSync(`${DIST}/demo`, { recursive: true });
mkdirSync(`${DIST}/en`);
cpSync(`${SITE}/static`, DIST, { recursive: true });
cpSync(`${SITE}/src/assets`, `${DIST}/assets`, { recursive: true });
cpSync(WASM, `${DIST}/assets/mhtml.wasm`);

mkdirSync(`${DIST}/extension/privacy`, { recursive: true });
for (const [name, file] of Object.entries(READER_IMAGES)) {
  cpSync(`${ROOT}/${file}`, `${DIST}/extension/${name}`);
}
mkdirSync(`${DIST}/quicklook`, { recursive: true });
mkdirSync(`${DIST}/en/quicklook`, { recursive: true });
for (const [name, file] of Object.entries(QUICKLOOK_IMAGES)) {
  cpSync(`${ROOT}/${file}`, `${DIST}/quicklook/${name}`);
}
function pngSize(file) {
  const buf = readFileSync(file);
  return { width: buf.readUInt32BE(16), height: buf.readUInt32BE(20) };
}
const qlPreviewSize = pngSize(`${DIST}/quicklook/preview.png`);
const qlAppSize = pngSize(`${DIST}/quicklook/app.png`);

// Browsers keep assets for a while. Their addresses change with their content, so
// that a new page never runs with old scripts or styles.
const js = `${DIST}/assets/js`;
const scripts = readdirSync(js).map((name) => `${js}/${name}`);
const hash = createHash('sha256');
const images = readdirSync(`${DIST}/assets/images`).map((name) => `${DIST}/assets/images/${name}`);
for (const name of Object.keys(READER_IMAGES)) images.push(`${DIST}/extension/${name}`);
for (const name of Object.keys(QUICKLOOK_IMAGES)) images.push(`${DIST}/quicklook/${name}`);
for (const file of [...scripts, ...images, `${DIST}/assets/site.css`, WASM]) hash.update(readFileSync(file));
const build = hash.digest('hex').slice(0, 10);
for (const file of scripts) {
  writeFileSync(file, readFileSync(file, 'utf8').replace(/'\.{1,2}\/[\w-]+\.(?:js|wasm)(?=')/g, `$&?v=${build}`));
}

// The homepages and the reader guides share a header, color preference and footer.
const template = (name) => readFileSync(`${SITE}/src/${name}.html`, 'utf8').trimEnd();
const layout = template('layout');
function writePage(name, navigation, values) {
  const data = { origin: ORIGIN, year: new Date().getFullYear(), build, ...values };
  const page = render(layout, {
    ...data,
    navigation: render(template(navigation), data),
    content: render(template(name), data),
  });
  writeFileSync(`${DIST}${data.path}index.html`, page + '\n');
}

const languages = Object.values(locales).map(({ lang, path }) => [lang, path]);
const alternateLinks = [...languages, ['x-default', '/']].map(([lang, path]) =>
  `<link rel="alternate" hreflang="${lang}" href="${ORIGIN}${path}">`).join('\n');
for (const [code, text] of Object.entries(locales)) {
  for (const theme of THEMES) {
    // The front page shows these; search engines should not list them.
    const page = mhtml(`${SITE}/content/release.${code}.md`, theme);
    writeFileSync(`${DIST}/demo/${code}-${theme}.html`, page.replace('<head>', '<head>\n<meta name="robots" content="noindex">'));
  }
  const parts = anatomy(mhtml(`${SITE}/content/sample.${code}.md`, 'auto'));
  const part = (bytes, title, body) => `<div><dt><span class="size">${size(bytes)}</span>${title}</dt><dd>${body}</dd></div>`;
  writePage('index', 'home-nav', {
    ...text,
    code,
    homePath: text.path,
    alternateLinks,
    ogImage: `/og-${code}.png`,
    ogWidth: 1200,
    ogHeight: 630,
    stringsJson: json(text.strings),
    jsonld: json({
      '@context': 'https://schema.org',
      '@type': 'SoftwareApplication',
      name: 'mhtml',
      description: text.description,
      url: ORIGIN + text.path,
      image: `${ORIGIN}/og-${code}.png`,
      inLanguage: text.lang,
      applicationCategory: 'DeveloperApplication',
      operatingSystem: 'Windows, macOS, Linux',
      softwareVersion: version,
      license: 'https://opensource.org/license/mit',
      isAccessibleForFree: true,
      offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' },
      downloadUrl: 'https://github.com/doggy8088/mhtml/releases/latest',
      author: { '@type': 'Person', name: 'Will 保哥', url: 'https://github.com/doggy8088', sameAs: ['https://github.com/doggy8088'] },
    }),
    heroMarkdown: highlight(readFileSync(`${SITE}/content/release.${code}.md`, 'utf8').replace(/^---[\s\S]*?---\s*/, '')),
    sampleMarkdown: escape(readFileSync(`${SITE}/content/sample.${code}.md`, 'utf8')),
    heroThemes: THEMES.filter((theme) => theme !== 'auto').map((theme) =>
      `<label><input type="radio" name="hero-theme" value="${theme}"${theme === 'airmail' ? ' checked' : ''}><i class="swatch ${theme}"></i>${theme}</label>`).join('\n          '),
    themeOptions: THEMES.map((theme) => `<option${theme === 'airmail' ? ' selected' : ''}>${theme}</option>`).join(''),
    insideLeadSized: text.insideLead.replace('{total}', size(parts.total)),
    parts: [
      part(parts.mermaid, text.insideMermaid, text.insideMermaidText.replace('{small}', size(parts.total - parts.mermaid))),
      part(parts.style, text.insideStyle, text.insideStyleText),
      part(parts.script, text.insideScript, text.insideScriptText),
      part(parts.content, text.insideContent, text.insideContentText),
    ].join('\n          '),
    usageList: text.usage.map(([command, meaning]) => `<div><dt><code>${escape(command)}</code></dt><dd>${meaning}</dd></div>`).join('\n          '),
    agentsAskList: text.agentsAsks.map(([ask, result]) => `<div><dt><q>${escape(ask)}</q></dt><dd>${result}</dd></div>`).join('\n          '),
  });
}

// These two pages have no English counterpart. Both work without scripts.
const reader = {
  ...zh,
  homePath: '/',
  alternateLinks: '',
  ogImage: '/extension/options.png',
  ogAlt: 'mhtml 的閱讀主題、文件顯示選項與航空信預覽',
  ogWidth: 1280,
  ogHeight: 800,
};
writePage('extension', 'extension-nav', {
  ...reader,
  path: '/extension/',
  title: 'mhtml — Markdown 閱讀器｜瀏覽器擴充功能',
  description: '在 Chrome、Edge、Firefox 和 Safari 閱讀 GitHub、Gist 與本機 Markdown。切換閱讀主題、複製含排版的內容，或下載單一 HTML 檔案。',
  guide: '',
  readerCurrent: ' aria-current="page"',
  privacyCurrent: '',
});

// Keep the policy text and its section links in one place. mhtml generates
// the outline from the headings; the first rule separates the summary.
const policy = execFileSync(MHTML, [
  `${ROOT}/extension/PRIVACY.md`, '-', '--no-config', '--check', '--lang', 'zh-TW',
  '--no-default-style', '--no-enhance', '--toc', '--toc-title', '本頁內容',
], { encoding: 'utf8' });
const parts = policy.match(/<main class="markdown-body">\s*<h1 id="([^"]+)">(.+?)<\/h1>\s*<nav class="toc">(.*?)<\/nav>\s*(.*?)<hr>(.*?)<\/main>/s);
if (!parts) throw new Error('Expected a title, outline and summary before the first rule in extension/PRIVACY.md');
const [, headingId, title, toc, summary, body] = parts;
writePage('privacy', 'extension-nav', {
  ...reader,
  path: '/extension/privacy/',
  title,
  description: '說明 mhtml 瀏覽器擴充功能會讀取哪些資料、如何在本機儲存與移除資料，以及使用時瀏覽器會連線到哪些網站。',
  guide: '/extension/',
  readerCurrent: '',
  privacyCurrent: ' aria-current="page"',
  heading: title.replace(/^(.+)隱私權政策$/, '<span>$1</span>隱私權政策'),
  headingId, toc, summary, body,
});

const PKG_DOWNLOAD_URL = 'https://github.com/doggy8088/mhtml/releases/latest/download/mhtml-macos-universal.pkg';
const PKG_SHA256_URL = `${PKG_DOWNLOAD_URL}.sha256`;

const qlAlternates = Object.values(locales).map(({ lang, qlPath }) => [lang, qlPath]);
const qlAlternateLinks = [...qlAlternates, ['x-default', '/quicklook/']].map(([lang, path]) =>
  `<link rel="alternate" hreflang="${lang}" href="${ORIGIN}${path}">`).join('\n');
for (const text of Object.values(locales)) {
  writePage('quicklook', 'quicklook-nav', {
    ...text,
    path: text.qlPath,
    homePath: text.path,
    otherQuicklookPath: text.qlOtherPath,
    title: text.qlTitle,
    description: text.qlDescription,
    alternateLinks: qlAlternateLinks,
    ogImage: '/quicklook/preview.png',
    ogAlt: text.qlOgAlt,
    ogWidth: qlPreviewSize.width,
    ogHeight: qlPreviewSize.height,
    qlPreviewWidth: qlPreviewSize.width,
    qlPreviewHeight: qlPreviewSize.height,
    qlAppWidth: qlAppSize.width,
    qlAppHeight: qlAppSize.height,
    pkgDownloadUrl: PKG_DOWNLOAD_URL,
    pkgSha256Url: PKG_SHA256_URL,
  });
}

const today = new Date().toISOString().slice(0, 10);
const alternates = Object.values(locales).map((text) => `<xhtml:link rel="alternate" hreflang="${text.lang}" href="${ORIGIN}${text.path}"/>`).join('');
const qlSitemapAlternates = Object.values(locales).map((text) => `<xhtml:link rel="alternate" hreflang="${text.lang}" href="${ORIGIN}${text.qlPath}"/>`).join('');
writeFileSync(`${DIST}/sitemap.xml`, `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">
${Object.values(locales).map((text) => `  <url><loc>${ORIGIN}${text.path}</loc><lastmod>${today}</lastmod>${alternates}</url>`).join('\n')}
${Object.values(locales).map((text) => `  <url><loc>${ORIGIN}${text.qlPath}</loc><lastmod>${today}</lastmod>${qlSitemapAlternates}</url>`).join('\n')}
  <url><loc>${ORIGIN}/extension/</loc><lastmod>${today}</lastmod></url>
  <url><loc>${ORIGIN}/extension/privacy/</loc><lastmod>${today}</lastmod></url>
</urlset>
`);
writeFileSync(`${DIST}/robots.txt`, `User-agent: *\nAllow: /\nSitemap: ${ORIGIN}/sitemap.xml\n`);
console.log(`site/dist is ready (mhtml ${version})`);
