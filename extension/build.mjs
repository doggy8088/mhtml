// Produce ready-to-load packages. Only the background environment and Firefox
// metadata differ. All scripts, fonts, icons and both WASM engines are local.
import { build } from 'esbuild';
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { ROOT, SITE, THEMES, WASM } from '../site/paths.mjs';

const dir = fileURLToPath(new URL('.', import.meta.url));
const read = (file) => readFileSync(file, 'utf8');
const version = read(ROOT + '/Cargo.toml').match(/^version = "(.+)"/m)[1];
const manifest = JSON.parse(read(dir + 'manifest.json'));
manifest.version = version;
// Only the repository's built-in artwork can become inline SVG on Raw pages.
// The same assets also supply the reader and standalone HTML through WASM.
const art = ['airmail', 'majolica', 'night-market'].flatMap((name) =>
  read(ROOT + '/assets/themes/' + name + '/style.css').match(/--[\w-]+: url\("data:image\/svg\+xml,[\s\S]*?"\);/g));
const illustrations = Object.fromEntries(art.map((value) => {
  const name = value.slice(2, value.indexOf(':'));
  const svg = value.slice(value.indexOf('<svg'), value.indexOf('</svg>') + 6);
  return [name, svg.replace(/\\\r?\n/g, '').replaceAll('%23', '#')];
}));
const bundled = await build({
  absWorkingDir: dir,
  entryPoints: ['background', 'github', 'raw', 'options', 'reader'].map((file) => 'src/' + file + '.js'),
  bundle: true,
  loader: { '.md': 'text', '.css': 'text' },
  write: false,
  outdir: 'dist',
  target: ['chrome112', 'firefox115', 'safari16.4'],
  define: { MHTML_THEMES: JSON.stringify(THEMES), MHTML_ART: JSON.stringify(illustrations) },
  // Run the same trusted code the CLI embeds, with the preview's document.
  // Never execute script text parsed from a rendered document.
  plugins: [{
    name: 'mhtml-interactions',
    setup(build) {
      build.onResolve({ filter: /^mhtml:interactions$/ }, () => ({ path: 'interactions', namespace: 'mhtml' }));
      build.onLoad({ filter: /.*/, namespace: 'mhtml' }, () => ({
        contents: [
          read(ROOT + '/assets/enhance.js'),
          read(ROOT + '/assets/ondine/ondine.js'),
          read(ROOT + '/assets/mermaid.js'),
          'export { enhance, renderDiagrams };',
        ].join('\n'),
      }));
    },
  }],
});

for (const browser of ['chrome', 'edge', 'firefox', 'safari']) {
  const out = dir + 'dist/' + browser;
  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  const config = { ...manifest };
  if (browser === 'safari') {
    config.options_ui = { page: 'options.html' };
    config.background = { scripts: ['background.js'], service_worker: 'background.js' };
  }
  if (browser === 'firefox') {
    config.background = { scripts: ['background.js'], persistent: false };
    config.browser_specific_settings = { gecko: {
      id: 'mhtml@doggy8088.github.io',
      data_collection_permissions: { required: ['none'] },
    } };
  }
  writeFileSync(out + '/manifest.json', JSON.stringify(config, null, 2) + '\n');
  for (const file of bundled.outputFiles) writeFileSync(out + '/' + file.path.split(/[\\/]/).pop(), file.contents);
  for (const file of ['github.css', 'options.html', 'reader.html', 'ui.css']) cpSync(dir + 'src/' + file, out + '/' + file);
  // Use the same drawings for the options page's six theme cards.
  writeFileSync(out + '/art.css', ':root[data-mhtml-reader] {\n' + art.join('\n') + '\n}\n' + read(dir + 'src/art.css'));
  cpSync(dir + 'icons', out + '/icons', { recursive: true });
  // The Web Store uses the 128px package icon with a 16px transparent inset.
  if (browser === 'chrome') cpSync(dir + 'cws/images/icon-128.png', out + '/icons/icon-128.png');
  cpSync(SITE + '/static/icons/icon-32.png', out + '/icons/icon-32.png');
  cpSync(SITE + '/static/favicon.svg', out + '/icons/logo.svg');
  cpSync(SITE + '/src/assets/fonts', out + '/fonts', { recursive: true });
  cpSync(ROOT + '/LICENSE', out + '/LICENSE');
  cpSync(ROOT + '/assets/ondine/LICENSE', out + '/LICENSE-ondine');
  cpSync(WASM, out + '/mhtml.wasm');
  console.log('extension/dist/' + browser + ' (mhtml ' + version + ')');
}
