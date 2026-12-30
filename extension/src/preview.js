import { api, send } from './api.js';
import { display, switchTheme } from './display.js';

// The child cannot run scripts. Only the packaged interactions in this parent
// operate on its DOM. Theme changes can reuse it without resetting interactions.
export function preview(container) {
  let latest = 0;
  let shown;
  return async (source, options) => {
    const id = ++latest;
    const page = await send('render', { source, options });
    if (id !== latest) return;
    const previous = shown?.frame;
    if (shown?.source === source &&
        switchTheme(previous.contentDocument.documentElement, page.html, shown.options, options)) {
      shown.options = options;
      return page;
    }
    const top = previous?.contentWindow.scrollY || 0;
    const frame = document.createElement('iframe');
    frame.title = source.name;
    frame.setAttribute('sandbox', 'allow-same-origin allow-downloads allow-popups allow-popups-to-escape-sandbox');
    // WebKit 218086 blocks even the parent's table and keyboard listeners in
    // a script-sandboxed document. Safari uses the static, script-free CSP
    // below to keep document code disabled while retaining those listeners.
    if (api.runtime.getURL('reader.html').startsWith('safari-web-extension:')) frame.sandbox.add('allow-scripts');
    frame.allow = 'clipboard-write';
    // An empty about:blank document uses quirks mode in Chromium.
    frame.srcdoc = `<!doctype html><html><head><meta charset="utf-8">
      <meta http-equiv="Content-Security-Policy" content="script-src 'none'; object-src 'none'; frame-src 'none'; form-action 'none'">
      </head><body></body></html>`;
    const ready = new Promise((resolve) => frame.addEventListener('load', resolve, { once: true }));
    frame.style.visibility = 'hidden';
    container.append(frame);
    await ready;
    if (id !== latest) {
      frame.remove();
      return;
    }
    try {
      display(frame.contentDocument, page.html);
      previous?.remove();
      frame.style.visibility = '';
      frame.contentWindow.scrollTo({ top, behavior: 'instant' });
      shown = { source, options, frame };
      return page;
    } catch (error) {
      frame.remove();
      throw error;
    }
  };
}
