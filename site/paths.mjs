// Where the site build finds and puts things.
import { fileURLToPath } from 'node:url';

export const SITE = fileURLToPath(new URL('.', import.meta.url)).replace(/\/$/, '');
export const ROOT = SITE.replace(/\/site$/, '');
export const DIST = `${SITE}/dist`;
export const MHTML = process.env.MHTML_BIN ?? `${ROOT}/target/debug/mhtml`;
export const WASM = `${SITE}/wasm/target/wasm32-unknown-unknown/release/mhtml_site.wasm`;
export const THEMES = ['auto', 'light', 'dark', 'airmail', 'majolica', 'night-market'];
export const ORIGIN = 'https://mhtml.gh.miniasp.com';
export const READER_IMAGES = {
  'reader.png': 'docs/extension-reader.png',
  'options.png': 'docs/extension-options.png',
  'github.png': 'extension/cws/images/github.png',
  'raw.png': 'extension/cws/images/raw.png',
  'night-market.png': 'extension/cws/images/night-market.png',
};
export const QUICKLOOK_IMAGES = {
  'preview.png': 'docs/quicklook-airmail.png',
  'app.png': 'docs/quicklook-app.png',
};
