// Runs in every page of the Windows reader, before the page's own scripts: the
// menu in the corner, the closing keys, and the title bar color. The menu lives
// in a shadow root and takes its colors from the page's theme variables.
(function () {
  'use strict';
  if (window !== window.top || !window.chrome || !chrome.webview) return;

  var preview = $PREVIEW;
  var tell = function (message) { chrome.webview.postMessage(message); };
  var zh = /^zh/i.test(navigator.language);
  var text = zh
    ? { menu: '選單', theme: '主題', print: '列印或存成 PDF', browser: '用瀏覽器開啟',
        remote: '這份文件有網路上的圖片。為了安全，這裡不會載入。', close: '關閉' }
    : { menu: 'Menu', theme: 'Theme', print: 'Print or save as PDF', browser: 'Open in browser',
        remote: 'This document has images from the web. For safety they are not loaded here.', close: 'Close' };
  // name, label, background, accent
  var themes = [
    ['auto', zh ? '跟隨系統' : 'System', 'linear-gradient(135deg, #fff 50%, #0d1117 50%)', '#2f81f7'],
    ['light', zh ? '淺色' : 'Light', '#fff', '#0969da'],
    ['dark', zh ? '深色' : 'Dark', '#0d1117', '#4493f8'],
    ['airmail', zh ? '航空信' : 'Airmail', '#eef3f7', '#c8202f'],
    ['majolica', zh ? '花磚' : 'Majolica', '#fbf7ee', '#0f6b5c'],
    ['night-market', zh ? '夜市' : 'Night market', '#1b1030', '#ffb02e'],
  ];

  var css =
    ':host { all: initial; position: fixed; right: 1.25rem; bottom: 1.25rem; z-index: 60;' +
    ' font: 15px/1.5 "Segoe UI", "Microsoft JhengHei UI", sans-serif; color: var(--mhtml-fg, CanvasText); }' +
    '@media print { :host { display: none; } }' +
    'button { font: inherit; color: inherit; background: none; border: 0; cursor: pointer; }' +
    'button:focus-visible { outline: 2px solid var(--mhtml-accent, Highlight); outline-offset: 2px; }' +
    '.open { display: grid; place-items: center; width: 2.6rem; height: 2.6rem; padding: 0; border-radius: 50%;' +
    ' border: 1px solid var(--mhtml-border, GrayText); background: var(--mhtml-bg, Canvas);' +
    ' color: var(--mhtml-muted, CanvasText); box-shadow: 0 2px 10px rgb(0 0 0 / .14); opacity: .55; transition: opacity .15s; }' +
    ':host(:hover) .open, .open:focus-visible, .open[aria-expanded=true] { opacity: 1; }' +
    '.open svg { width: 20px; fill: currentColor; }' +
    '.panel { position: absolute; right: 0; bottom: 3.2rem; width: 15rem; padding: .5rem; border-radius: 12px;' +
    ' border: 1px solid var(--mhtml-border, GrayText); background: var(--mhtml-bg, Canvas); box-shadow: 0 8px 30px rgb(0 0 0 / .22); }' +
    '.panel[hidden] { display: none; }' +
    '.title { padding: .25rem .6rem; font-size: 13px; color: var(--mhtml-muted, CanvasText); }' +
    '.panel button { display: flex; align-items: center; gap: .7rem; width: 100%; padding: .42rem .6rem; border-radius: 7px; text-align: start; }' +
    '.panel button:hover { background: color-mix(in srgb, var(--mhtml-accent, Highlight) 12%, transparent); }' +
    '.panel button[aria-checked=true] { font-weight: 600; }' +
    '.panel button[aria-checked=true]::after { content: "✓"; margin-inline-start: auto; color: var(--mhtml-accent, Highlight); }' +
    '.dot { flex: none; box-sizing: border-box; width: 18px; height: 18px; border-radius: 50%; border: 1px solid rgb(128 128 128 / .6); display: grid; place-items: center; }' +
    '.dot i { width: 8px; height: 8px; border-radius: 50%; }' +
    '.note { position: fixed; left: 50%; bottom: 1.25rem; transform: translateX(-50%); display: flex; flex-wrap: wrap;' +
    ' align-items: center; gap: .3rem .6rem; width: max-content; max-width: calc(100vw - 9rem); padding: .55rem .6rem .55rem 1rem; border-radius: 12px;' +
    ' border: 1px solid var(--mhtml-border, GrayText); background: var(--mhtml-bg, Canvas); box-shadow: 0 8px 30px rgb(0 0 0 / .18); }' +
    '.note button { padding: .25rem .6rem; border-radius: 7px; color: var(--mhtml-accent, LinkText); font-weight: 600; }' +
    '.note button:hover { background: color-mix(in srgb, var(--mhtml-accent, Highlight) 12%, transparent); }' +
    'hr { margin: .4rem .6rem; border: 0; border-top: 1px solid var(--mhtml-border, GrayText); }' +
    '@media (prefers-reduced-motion: reduce) { .open { transition: none; } }';

  function build() {
    var host = document.createElement('mhtml-reader-menu');
    var root = host.attachShadow({ mode: 'closed' });
    var style = document.createElement('style');
    style.textContent = css;

    var open = document.createElement('button');
    open.className = 'open';
    open.title = text.menu;
    open.setAttribute('aria-label', text.menu);
    open.setAttribute('aria-expanded', 'false');
    open.innerHTML = '<svg viewBox="0 0 20 20" aria-hidden="true"><circle cx="4" cy="10" r="1.7"/><circle cx="10" cy="10" r="1.7"/><circle cx="16" cy="10" r="1.7"/></svg>';

    var panel = document.createElement('div');
    panel.className = 'panel';
    panel.hidden = true;
    panel.setAttribute('role', 'menu');

    function show(visible) {
      panel.hidden = !visible;
      open.setAttribute('aria-expanded', String(visible));
      if (visible) (panel.querySelector('[aria-checked=true]') || panel.querySelector('button')).focus();
    }
    function item(label, act) {
      var button = document.createElement('button');
      button.append(label);
      button.addEventListener('click', function () { show(false); act(); });
      panel.append(button);
      return button;
    }

    var title = document.createElement('div');
    title.className = 'title';
    title.textContent = text.theme;
    panel.append(title);
    themes.forEach(function (theme) {
      var button = item(theme[1], function () { tell('theme ' + theme[0]); });
      button.setAttribute('role', 'menuitemradio');
      button.setAttribute('aria-checked', String(document.documentElement.dataset.theme === theme[0]));
      var dot = document.createElement('span');
      dot.className = 'dot';
      dot.style.background = theme[2];
      dot.append(document.createElement('i'));
      dot.firstChild.style.background = theme[3];
      button.prepend(dot);
    });
    panel.append(document.createElement('hr'));
    item(text.print, function () { window.print(); }).setAttribute('role', 'menuitem');
    item(text.browser, function () { tell('browser'); }).setAttribute('role', 'menuitem');

    open.addEventListener('click', function () { show(panel.hidden); });
    panel.addEventListener('keydown', function (event) {
      if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
      event.preventDefault();
      var buttons = Array.from(panel.querySelectorAll('button'));
      var step = event.key === 'ArrowDown' ? 1 : -1;
      var at = buttons.indexOf(root.activeElement);
      buttons[(at + step + buttons.length) % buttons.length].focus();
    });
    document.addEventListener('pointerdown', function (event) {
      if (event.target !== host) show(false);
    });

    root.append(style, open, panel);
    var remote = Array.from(document.images).some(function (image) {
      return /^https?:/.test(image.src) && image.src.indexOf(location.origin + '/') !== 0;
    });
    if (remote) {
      var note = document.createElement('div');
      note.className = 'note';
      note.setAttribute('role', 'status');
      note.append(text.remote);
      [[text.browser, function () { tell('browser'); }], [text.close, function () { note.remove(); }]].forEach(function (action) {
        var button = document.createElement('button');
        button.append(action[0]);
        button.addEventListener('click', action[1]);
        note.append(button);
      });
      root.append(note);
    }
    // Outside <body>, so neither the page's layout nor its copy includes it.
    document.documentElement.append(host);
    // mhtml's own back-to-top button sits in the same corner.
    var room = document.createElement('style');
    room.textContent = '.mhtml-top { bottom: 4.5rem !important; }';
    document.head.append(room);

    window.addEventListener('keydown', function (event) {
      var into = event.composedPath()[0];
      var typing = into instanceof Element && into.matches('input:not([type=checkbox]), textarea, select, button, summary, [contenteditable]');
      if (event.key === 'Escape' && !panel.hidden) {
        event.preventDefault();
        show(false);
        open.focus();
      } else if ((event.ctrlKey && event.key.toLowerCase() === 'w') ||
          (preview && event.key === 'Escape') ||
          (preview && event.key === ' ' && !typing && !event.repeat)) {
        event.preventDefault();
        tell('close');
      }
    }, true);
  }

  function ready() {
    var color = getComputedStyle(document.body).backgroundColor;
    if (/, 0\)$/.test(color)) color = getComputedStyle(document.documentElement).backgroundColor;
    tell('ready ' + (color.match(/\d+/g) || []).slice(0, 3).join(' '));
  }

  // A long document is worth showing before all of it has loaded.
  var early = setTimeout(function () { if (document.body) ready(); }, 150);
  document.addEventListener('DOMContentLoaded', function () {
    clearTimeout(early);
    build();
    ready();
    matchMedia('(prefers-color-scheme: dark)').addEventListener('change', ready);
  });
})();
