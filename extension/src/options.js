import { bindMarkdownFile } from '../../site/src/assets/js/files.js';
import { api, send, settings, themes } from './api.js';
import { defaults } from './settings.js';
import { preview } from './preview.js';
import { themeLabels, themePicker } from './theme-picker.js';
import markdown from './sample.md';

const $ = (id) => document.getElementById(id);
const form = $('settings');
const fields = form.elements;
const render = preview($('preview'));
const showTheme = themePicker($('theme-picker'), (message) => status(message, true));
const cssFields = { accent: 'color', width: 'max-width', font: 'font-family', fontSize: 'font-size' };
const sample = { markdown, name: '週末讀書會.md' };

for (const theme of themes) {
  const label = document.createElement('label');
  const radio = document.createElement('input');
  radio.type = 'radio';
  radio.name = 'theme';
  radio.value = theme;
  const cover = document.createElement('span');
  cover.className = 'cover ' + theme;
  cover.setAttribute('aria-hidden', 'true');
  label.append(radio, cover, themeLabels[theme]);
  $('themes').append(label);
}

function status(message, error = false) {
  $('status').textContent = message;
  $('status').classList.toggle('error', error);
}

function fill(values) {
  for (const [name, value] of Object.entries(values)) {
    if (typeof value === 'boolean') fields[name].checked = value;
    else fields[name].value = value;
  }
}

function read() {
  const values = {};
  for (const [name, fallback] of Object.entries(defaults)) {
    values[name] = typeof fallback === 'boolean' ? fields[name].checked : fields[name].value.trim();
  }
  values.tocTitle ||= defaults.tocTitle;
  return values;
}

function validate(input) {
  const value = input.value.trim();
  const property = cssFields[input.name];
  let error = '';
  if (value && property && (/[;{}<>]/.test(value) || !CSS.supports(property, value))) {
    error = '請輸入有效的樣式值。';
  }
  if (input.name === 'lang' && value) {
    try { Intl.getCanonicalLocales(value); }
    catch { error = '請輸入有效的語言代碼，例如 zh-TW。'; }
  }
  input.setCustomValidity(error);
}

function sync(options) {
  const plain = options.contentOnly;
  for (const input of form.querySelectorAll('input')) {
    input.disabled = (plain && !['contentOnly', 'smartPunctuation', 'autoConvert', 'lang'].includes(input.name))
      || (!options.defaultStyle && input.name === 'enhance');
  }
  $('toc-title').hidden = plain || !options.toc;
  showTheme(options);
}

let revision = 0;
async function update(save) {
  const id = ++revision;
  try {
    const options = read();
    sync(options);
    for (const input of form.querySelectorAll('input[type=text]')) validate(input);
    if (!form.reportValidity()) return status('請修正設定後再儲存。', true);
    if (save) await api.storage.local.set(options);
    if (id !== revision) return;
    status(save ? '已儲存' : '變更會自動儲存');
    if (await render(sample, options)) {
      // A click in the preview transfers keyboard focus into the child.
      $('preview').querySelector('iframe').contentDocument.addEventListener('keydown', escapePreview);
    }
  } catch (error) {
    if (id === revision) status(error.message, true);
  }
}

form.addEventListener('submit', (event) => event.preventDefault());
form.addEventListener('change', () => update(true));
// A preview or another open document can change the theme. Only synchronize
// this field so other edits in progress aren't replaced or written back.
api.storage.onChanged.addListener((changes, area) => {
  if (area !== 'local' || !changes.theme) return;
  const value = changes.theme.newValue;
  const theme = themes.includes(value) ? value : defaults.theme;
  if (fields.theme.value === theme) return;
  fields.theme.value = theme;
  update(false);
});
$('reset').addEventListener('click', () => {
  fill(defaults);
  update(true);
});

function expand(on) {
  document.body.classList.toggle('expanded', on);
  $('expand').setAttribute('aria-expanded', String(on));
  $('expand').textContent = on ? '返回設定' : '放大預覽';
  $('expand').focus();
}
$('expand').addEventListener('click', () => expand(!document.body.classList.contains('expanded')));
function escapePreview(event) {
  if (event.key === 'Escape' && document.body.classList.contains('expanded')) expand(false);
}
addEventListener('keydown', escapePreview);

const dialog = $('document');
const editor = $('markdown');
let fileName = '';
const cancelRead = bindMarkdownFile($('open-file'), $('file'), editor, (text, name) => {
  fileName = name;
  $('file-label').textContent = name;
  $('open-error').textContent = '';
  editor.value = text;
  editor.focus();
}, (error) => { $('open-error').textContent = '無法讀取檔案。' + error.message; });

$('open').addEventListener('click', () => dialog.showModal());
$('cancel').addEventListener('click', () => dialog.close());
editor.addEventListener('keydown', (event) => {
  if (event.key === 'Enter' && (event.ctrlKey || event.metaKey) && !event.isComposing) {
    event.preventDefault();
    if (!$('read').disabled) $('open-form').requestSubmit();
  }
});
dialog.addEventListener('close', () => {
  cancelRead();
  fileName = '';
  $('file-label').textContent = 'Markdown 原文';
  $('open-error').textContent = '';
  $('open-form').reset();
});
$('open-form').addEventListener('submit', async (event) => {
  event.preventDefault();
  if (!editor.value.trim()) {
    $('open-error').textContent = '請先貼上 Markdown 或選擇檔案。';
    return;
  }
  $('read').disabled = true;
  try {
    const title = $('title').value.trim();
    await send('open', { name: fileName || title || 'Markdown', title, markdown: editor.value });
    dialog.close();
  } catch (error) {
    $('open-error').textContent = error.message;
  } finally {
    $('read').disabled = false;
  }
});

async function start() {
  try {
    fill(await settings());
    await update(false);
  } catch (error) {
    status(error.message, true);
  }
}
start();
