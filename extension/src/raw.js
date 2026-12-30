import { api, send, settings } from './api.js';
import { bindCopy } from './clipboard.js';
import { display, switchTheme } from './display.js';
import { decorateRaw } from './raw-art.js';
import { isMarkdownDocument, sourceName, sourceURL } from './settings.js';
import { themePicker } from './theme-picker.js';

function controls(source, toggle, currentDocument) {
  const bar = document.createElement('nav');
  bar.setAttribute('aria-label', 'mhtml');
  bar.className = 'mhtml-reader';
  const shadow = bar.attachShadow({ mode: 'open' });
  const style = document.createElement('style');
  style.textContent = `
    :host { position:sticky; top:0; z-index:30; display:flex; order:-1; flex-wrap:wrap;
      box-sizing:border-box; align-items:center; padding:8px 16px; gap:8px;
      background:var(--mhtml-bg, Canvas); color:var(--mhtml-fg, CanvasText);
      border-bottom:1px solid var(--mhtml-border, #8885);
      font:600 14px/1.4 system-ui, sans-serif; }
    b { margin-right:auto }
    .actions { display:flex; align-items:center; gap:inherit; flex-wrap:wrap; }
    .actions button { color:inherit; font:inherit; font-size:13px; background:transparent;
      border:1px solid var(--mhtml-border, #8886); border-radius:6px;
      cursor:pointer; min-height:36px; padding:5px 10px; }
    .actions button:hover { background:var(--mhtml-inline-code-bg, #8882); }
    .copy-status { position:fixed; bottom:20px; left:50%; transform:translateX(-50%); z-index:1000;
      width:max-content; max-width:90vw; pointer-events:none; padding:9px 14px; border-radius:8px;
      background:var(--mhtml-fg, CanvasText); color:var(--mhtml-bg, Canvas); }
    .copy-status:empty { padding:0; }
    [role=alert]:empty { display:none; }
    @media (max-width:680px) {
      .actions { flex-basis:100%; justify-content:flex-end; }
    }
    @media (max-width:440px) {
      :host { gap:5px; padding:8px; }
      .actions { justify-content:space-between; }
      .actions button { padding:6px; }
    }
    @media (max-width:350px) {
      :host { gap:4px; }
      .actions button { padding-inline:4px; }
    }
    @media print { :host { display:none } }
  `;
  const brand = document.createElement('b');
  brand.textContent = 'mhtml';
  const notice = document.createElement('span');
  notice.setAttribute('role', 'alert');
  const picker = document.createElement('div');
  const actions = document.createElement('div');
  actions.className = 'actions';
  shadow.append(style, brand, notice, picker, actions);
  const showTheme = themePicker(picker, (message) => { notice.textContent = message; });
  function addButton(label) {
    const button = document.createElement('button');
    button.textContent = label;
    actions.append(button);
    return button;
  }
  function action(label, task) {
    const button = addButton(label);
    button.addEventListener('click', async (event) => {
      if (!event.isTrusted || button.disabled) return;
      notice.textContent = '';
      button.disabled = true;
      try { await task(button); }
      catch (error) { notice.textContent = error.message; }
      finally { button.disabled = false; }
    });
    return button;
  }
  const mode = action('顯示原文', toggle);
  bindCopy(addButton('複製'), source, currentDocument);
  action('另開閱讀器', () => send('open', source));
  action('偏好設定', () => send('options'));
  return { bar, mode, showTheme };
}

function watch() {
  const original = document.documentElement;
  let toolbar, source, rendered, controller, shown;
  let generation = 0;
  function updateHeight() {
    if (rendered?.isConnected) rendered.style.setProperty('--mhtml-toolbar-height', toolbar.bar.offsetHeight + 'px');
  }
  const resize = new ResizeObserver(updateHeight);

  function restore() {
    controller?.abort();
    resize.disconnect();
    toolbar?.bar.remove();
    if (original !== document.documentElement) document.documentElement.replaceWith(original);
    toolbar = null;
    rendered = null;
    shown = null;
  }

  function toggle() {
    const raw = document.documentElement === rendered;
    document.documentElement.replaceWith(raw ? original : rendered);
    document.body.prepend(toolbar.bar);
    toolbar.mode.textContent = raw ? '美化版' : '顯示原文';
    toolbar.showTheme(shown, raw);
    updateHeight();
  }

  async function update() {
    const current = ++generation;
    try {
      const options = await settings();
      if (current !== generation) return;
      if (!options.autoConvert) return restore();
      // The browser already decoded the response. Do not refetch private URLs
      // or include our toolbar when preferences change.
      source ??= { markdown: document.body.textContent, name: sourceName(location.href), base: sourceURL(location.href) };
      const page = await send('render', { source, options });
      if (current !== generation) return;
      const keepOriginal = rendered && document.documentElement === original;
      if (switchTheme(rendered, page.html, shown, options, decorateRaw)) {
        shown = options;
        toolbar.showTheme(options, keepOriginal);
        return;
      }
      toolbar ??= controls(source, toggle, () => document.documentElement === rendered ? document : null);
      controller?.abort();
      controller = new AbortController();
      display(document, page.html, controller.signal, decorateRaw);
      rendered = document.documentElement;
      shown = options;
      if (keepOriginal) toggle();
      else {
        document.body.prepend(toolbar.bar);
        toolbar.showTheme(options);
        updateHeight();
      }
      resize.observe(toolbar.bar);
    } catch (error) {
      if (current !== generation) return;
      restore();
      console.warn('mhtml 未套用排版。', error.message);
    }
  }

  api.storage.onChanged.addListener((_, area) => {
    if (area === 'local') update();
  });
  update();
}

if (isMarkdownDocument(location.href, document.contentType)) watch();
