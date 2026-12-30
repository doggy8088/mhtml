import { fileName } from '../../site/src/assets/js/files.js';
import { api, settings } from './api.js';
import { bindCopy } from './clipboard.js';
import { preview } from './preview.js';
import { themePicker } from './theme-picker.js';

const $ = (id) => document.getElementById(id);
const render = preview($('preview'));
const showTheme = themePicker($('theme-picker'), (message) => { $('status').textContent = message; });
let source;
let page;
let options;
let revision = 0;

// The tab may load before tabs.create() resolves in the background. Subscribe
// first, then look for an existing document (including on reload).
async function readSource() {
  const { id } = await api.tabs.getCurrent();
  const key = 'document:' + id;
  let receive;
  const arrived = new Promise((resolve) => { receive = resolve; });
  const listen = (changes, area) => {
    if (area === 'session' && changes[key]?.newValue) receive(changes[key].newValue);
  };
  api.storage.onChanged.addListener(listen);
  const timer = setTimeout(() => receive(null), 10000);
  try {
    const data = (await api.storage.session.get(key))[key] || await arrived;
    if (!data) throw new Error('找不到這份文件，請從原始頁面重新開啟美化版。');
    return data;
  } finally {
    clearTimeout(timer);
    api.storage.onChanged.removeListener(listen);
  }
}

async function update() {
  const id = ++revision;
  $('download').disabled = true;
  try {
    const latest = await settings();
    if (id !== revision) return;
    options = latest;
    showTheme(options, !$('source').hidden);
    const next = await render(source, options);
    if (!next || id !== revision) return;
    page = next;
    document.title = page.title + ' · mhtml';
    const lines = [...new Set(page.warnings.map(({ line }) => line))];
    $('status').textContent = lines.length ? '第 ' + lines.slice(0, 10).join('、') + ' 行的強調標記在 GitHub 上可能顯示為原文。' : '';
    $('download').disabled = false;
    $('copy').disabled = false;
  } catch (error) {
    if (id === revision) $('status').textContent = error.message;
  }
}

$('original').addEventListener('click', () => {
  const raw = $('source').hidden;
  $('preview').inert = raw;
  $('source').hidden = !raw;
  $('original').textContent = raw ? '美化版' : '顯示原文';
  $('original').setAttribute('aria-pressed', String(raw));
  if (options) showTheme(options, raw);
  $('copy').disabled = !raw && !page;
});
$('download').addEventListener('click', () => {
  const link = document.createElement('a');
  link.href = URL.createObjectURL(new Blob([page.html], { type: 'text/html;charset=utf-8' }));
  link.download = fileName(page.title);
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 60000);
});
$('settings').addEventListener('click', async () => {
  try { await api.runtime.openOptionsPage(); }
  catch (error) { $('status').textContent = error.message; }
});

async function start() {
  try {
    source = await readSource();
    $('source').textContent = source.markdown;
    $('filename').textContent = source.name;
    bindCopy($('copy'), source, () =>
      $('source').hidden ? $('preview').querySelector('iframe').contentDocument : null);
    $('original').disabled = false;
    api.storage.onChanged.addListener((_, area) => {
      if (area === 'local') update();
    });
    await update();
  } catch (error) {
    $('status').textContent = error.message;
  }
}
start();
