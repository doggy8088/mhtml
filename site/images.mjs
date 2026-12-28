// Regenerates the icons and social cards in site/static (run by `make site-images`,
// after `make site`). They change rarely, so they are committed.
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import en from './locales/en.mjs';
import zh from './locales/zh-TW.mjs';
import { DIST, SITE } from './paths.mjs';

const out = `${SITE}/static`;
const work = mkdtempSync(`${tmpdir()}/mhtml-images-`);

function shoot(html, file, width, height) {
  writeFileSync(`${work}/page.html`, html);
  execFileSync(process.env.CHROME, [
    '--headless=new', '--disable-gpu', '--hide-scrollbars', '--force-device-scale-factor=1', '--allow-file-access-from-files',
    '--default-background-color=00000000', '--virtual-time-budget=3000', `--user-data-dir=${work}/profile`,
    `--window-size=${width},${height}`, `--screenshot=${file}`, `file://${work}/page.html`,
  ], { stdio: 'ignore' });
}

// Drawn once at 1024 px, then scaled down. Home screens round the corners
// themselves and show transparency as black, so Apple's icon is a full square.
const svg = readFileSync(`${out}/favicon.svg`, 'utf8');
const icon = (background) => `<!doctype html><style>body{margin:0;background:${background}}svg{display:block;width:100vw}</style>${svg}`;
shoot(icon('transparent'), `${work}/icon.png`, 1024, 1024);
shoot(icon('#ffe14d'), `${work}/square.png`, 1024, 1024);
const resize = (from, size, to) => execFileSync('magick', [`${work}/${from}.png`, '-resize', `${size}x${size}`, '-strip', to]);
for (const size of [32, 192, 512]) resize('icon', size, `${out}/icons/icon-${size}.png`);
resize('square', 180, `${out}/icons/apple-touch-icon.png`);
execFileSync('magick', [`${work}/icon.png`, '-define', 'icon:auto-resize=48,32,16', `${out}/favicon.ico`]);

for (const [code, text] of Object.entries({ 'zh-TW': zh, en })) {
  shoot(`<!doctype html><html lang="${text.lang}"><meta charset="utf-8">
<link rel="stylesheet" href="file://${DIST}/assets/site.css">
<style>
  :root { color-scheme: light }
  body { width: 1200px; height: 630px; overflow: hidden; background: #ffe14d; color: #1b1742 }
  .text { position: absolute; left: 56px; top: 56px; width: 520px }
  .name { display: flex; align-items: center; gap: 14px; font: 800 34px/1 var(--sans) }
  .name img { width: 46px; border-radius: 8px; box-shadow: 0 0 0 2px #1b1742 }
  h1 { margin-top: 110px; font-size: 60px; line-height: 1.15; letter-spacing: -.03em }
  code { position: absolute; left: 56px; bottom: 56px; padding: 14px 22px; border-radius: 8px; background: #1b1742; color: #fff; font-size: 24px }
  iframe { position: absolute; left: 610px; top: 56px; width: 760px; height: 800px; border: 0; border-radius: 14px; box-shadow: 0 0 0 3px #1b1742 }
</style>
<div class="text"><div class="name"><img src="file://${out}/favicon.svg">mhtml</div><h1>${text.headline}</h1></div>
<code>npx mhtml-cli README.md</code>
<iframe src="file://${DIST}/demo/${code}-airmail.html"></iframe></html>`, `${out}/og-${code}.png`, 1200, 630);
}
rmSync(work, { recursive: true });
