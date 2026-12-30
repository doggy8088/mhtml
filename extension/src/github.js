import { send } from './api.js';
import { markdownURL, overviewURL, rawSource } from './github-source.js';

const rawSelector = [
  '.file-actions a[href*="/raw/"]',
  'a[data-testid="raw-button"][href]',
  'a[data-telemetry-action="code_view.blob.raw"][href]',
  'a#raw-url[href]',
].join(',');
const buttons = new Map();

function insert(before, read) {
  const button = document.createElement('button');
  button.className = 'mhtml-pretty';
  button.type = 'button';
  button.textContent = '美化版';
  button.title = '在新分頁用 mhtml 閱讀';
  button.addEventListener('click', async (event) => {
    if (!event.isTrusted || button.disabled) return;
    button.disabled = true;
    button.textContent = '載入中…';
    try {
      const source = await read();
      if (source.gist) await send('gist', source.gist);
      else await send('open', source);
    } catch (error) {
      const notice = document.createElement('span');
      notice.className = 'mhtml-error';
      notice.setAttribute('role', 'alert');
      notice.textContent = 'mhtml 無法開啟。' + error.message;
      button.before(notice);
      setTimeout(() => notice.remove(), 8000);
    } finally {
      button.textContent = '美化版';
      button.disabled = false;
    }
  });
  before.before(button);
  return button;
}

let lastScript;
let lastPayload;
function payload() {
  const script = document.querySelector('react-app script[data-target="react-app.embeddedData"]');
  if (lastScript !== script) {
    lastScript = script;
    try { lastPayload = JSON.parse(script?.textContent || '{}').payload; }
    catch { lastPayload = undefined; }
  }
  return lastPayload;
}

function repository(add) {
  const current = document.querySelector('a[data-telemetry-action^="repo.overview.view_"][aria-current="page"]');
  const nav = current?.closest('nav');
  let anchor = nav?.nextElementSibling;
  while (anchor?.matches('.mhtml-pretty, .mhtml-error')) anchor = anchor.nextElementSibling;
  if (anchor) {
    const label = current.querySelector('[data-content]')?.dataset.content || current.textContent.trim();
    const url = overviewURL(payload(), location, label);
    if (url) add(anchor, url, () => rawSource(url));
  }
}

function issue(add) {
  const item = payload()?.issueViewerRoute?.data?.repository?.issue;
  if (!item?.url || new URL(item.url).pathname !== location.pathname) return;
  const attach = (container, entry) => {
    if (!container || !entry.body?.trim()) return;
    const menu = container.querySelector('button[aria-haspopup="true"], button[aria-haspopup="menu"]');
    if (menu) add(menu, entry.id, () => ({ name: item.title, markdown: entry.body, base: item.url }));
  };
  attach(document.querySelector('[data-testid="issue-body"]'), item);
  for (const { comment } of item.conversation?.entries ?? []) {
    if (comment?.databaseId) attach(document.getElementById('issuecomment-' + comment.databaseId), comment);
  }
}

// Pull requests expose the unrendered description and discussion in their
// "Copy Markdown" menu items. Reading their value never touches the clipboard.
function discussion(add) {
  for (const copy of document.querySelectorAll('.timeline-comment-actions clipboard-copy[data-dd-action-name$=".copy_markdown"][value]')) {
    const menu = copy.closest('details');
    const markdown = copy.getAttribute('value');
    if (!menu || !markdown.trim() || menu.closest('.markdown-body')) continue;
    add(menu, markdown, () => ({ name: document.title, markdown, base: location.href }));
  }
}

function scan() {
  const active = new Set();
  function add(anchor, key, read) {
    if (active.has(anchor)) return;
    active.add(anchor);
    const previous = buttons.get(anchor);
    if (previous?.key === key && previous.button.isConnected) return;
    previous?.button.remove();
    buttons.set(anchor, { key, button: insert(anchor, read) });
  }
  for (const raw of document.querySelectorAll(rawSelector)) {
    if (raw.closest('.markdown-body') || !markdownURL(raw.href)) continue;
    add(raw, raw.href, () => location.hostname === 'gist.github.com'
      ? { gist: raw.href } : rawSource(raw.href));
  }
  if (location.hostname === 'github.com') {
    repository(add);
    if (/^\/[^/]+\/[^/]+\/issues\/\d+/.test(location.pathname)) issue(add);
    if (/^\/[^/]+\/[^/]+\/pull\/\d+/.test(location.pathname)) discussion(add);
  }
  for (const [anchor, { button }] of buttons) {
    if (!active.has(anchor)) {
      button.remove();
      buttons.delete(anchor);
    }
  }
}

// GitHub navigates and replaces parts of pages without reloading the tab.
if (document.contentType === 'text/html') {
  let pending = false;
  function schedule() {
    if (pending) return;
    pending = true;
    requestAnimationFrame(() => {
      pending = false;
      scan();
    });
  }
  new MutationObserver(schedule).observe(document.body, {
    childList: true, subtree: true, attributes: true, attributeFilter: ['href', 'aria-current'],
  });
  addEventListener('turbo:load', schedule);
  addEventListener('popstate', schedule);
  // Hidden tabs can defer requestAnimationFrame until they are selected.
  scan();
}
