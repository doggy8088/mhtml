import { send } from './api.js';
import { display } from './display.js';

// Each render gets its own document and event handlers. The child cannot run
// scripts. Only the packaged interactions in this parent operate on its DOM.
export function preview(container) {
  let latest = 0;
  return async (source, options) => {
    const id = ++latest;
    const page = await send('render', { source, options });
    if (id !== latest) return;
    const previous = container.querySelector('iframe');
    const top = previous?.contentWindow.scrollY || 0;
    const frame = document.createElement('iframe');
    frame.title = source.name;
    frame.setAttribute('sandbox', 'allow-same-origin allow-downloads allow-popups allow-popups-to-escape-sandbox');
    frame.allow = 'clipboard-write';
    // An empty about:blank document uses quirks mode in Chromium.
    frame.srcdoc = '<!doctype html><html><head><meta charset="utf-8"></head><body></body></html>';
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
      return page;
    } catch (error) {
      frame.remove();
      throw error;
    }
  };
}
