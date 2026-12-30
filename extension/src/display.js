import { enhance, renderDiagrams } from 'mhtml:interactions';

function scrollToId(doc, fragment) {
  let id;
  try { id = decodeURIComponent(fragment.slice(1)); } catch { return; }
  const target = id ? doc.getElementById(id) : doc.documentElement;
  target?.scrollIntoView();
}

// Built-in themes share the Markdown body. Swap only their styles and optional
// cover, leaving live tables, diagrams, selections and scroll position intact.
export function switchTheme(root, html, previous, options, prepare) {
  if (!root || !previous || Object.keys(options).some((key) =>
    key !== 'theme' && key !== 'autoConvert' && previous[key] !== options[key])) return false;
  if (previous.theme === options.theme || options.contentOnly) return true;

  // Stop before the article so no external images or embedded runtimes are
  // loaded a second time. Fall back to a full render for a different template.
  const end = html.indexOf('<main class="markdown-body');
  if (end === -1) return false;
  const parsed = new DOMParser().parseFromString(html.slice(0, end), 'text/html');
  const doc = root.ownerDocument;
  const view = doc.defaultView;
  const bar = root.querySelector('body > nav.mhtml-reader');
  // Anchor the visible block, not a pixel offset. Theme covers and line
  // wrapping can move that block even when the text stays the same.
  let anchor;
  if (root.isConnected && view.scrollY > 0) {
    const edge = bar?.offsetHeight || 0;
    anchor = doc.elementFromPoint(view.innerWidth / 2, edge + 1)?.closest('main.markdown-body > *');
    if (!anchor) {
      // The top of the viewport can land in the margin between paragraphs.
      const main = root.querySelector('main.markdown-body');
      if (main) anchor = Array.from(main.children).find((item) => item.getBoundingClientRect().bottom > edge);
    }
  }
  const top = anchor?.getBoundingClientRect().top;
  for (const style of root.querySelectorAll('head > style[id^="mhtml-"]')) style.remove();
  root.querySelector('head').append(...parsed.head.querySelectorAll('style[id^="mhtml-"]'));
  root.querySelector('body > header.air-cover')?.remove();
  const cover = parsed.querySelector('body > header.air-cover');
  if (cover) {
    if (bar) bar.after(cover);
    else root.querySelector('body').prepend(cover);
  }
  root.dataset.theme = parsed.documentElement.dataset.theme;
  prepare?.(root);
  if (anchor) view.scrollBy({ top: anchor.getBoundingClientRect().top - top, behavior: 'instant' });
  return true;
}

// Only mhtml's sanitized output enters the DOM. Discard executable scripts,
// including the CLI's own copies. Keep the inert data block used by Ondine.
export function display(doc, html, signal, prepare) {
  const preview = html.replace('<head>', '<head><meta name="referrer" content="no-referrer">');
  const parsed = new DOMParser().parseFromString(preview, 'text/html');
  const interactive = parsed.querySelector('script#mhtml-enhance-js');
  const mermaid = parsed.querySelector('script#mhtml-mermaid-runtime');
  for (const script of parsed.querySelectorAll('script:not([type="application/octet-stream"])')) script.remove();
  const root = doc.adoptNode(parsed.documentElement);
  root.setAttribute('data-mhtml-reader', '');
  prepare?.(root);
  doc.documentElement.replaceWith(root);
  const view = doc.defaultView;
  root.addEventListener('click', (event) => {
    const link = event.target.closest?.('a[href]');
    if (!link || event.defaultPrevented) return;
    const href = link.getAttribute('href');
    if (href.startsWith('#')) {
      event.preventDefault();
      scrollToId(doc, href);
    } else if (!link.hasAttribute('download')) {
      // A sandboxed Raw response can disallow popups. Only the reader's
      // embedded preview needs a new tab to avoid navigating the frame.
      if (view !== view.top) link.target = '_blank';
      link.rel = 'noopener noreferrer';
    }
  });
  if (interactive) enhance(doc, view, view.navigator, signal);
  if (mermaid) {
    renderDiagrams(doc);
    // Keep the embedded module in the export, not in every live preview.
    root.querySelector('script#mhtml-mermaid-wasm')?.remove();
  }
  if (view.location.hash) scrollToId(doc, view.location.hash);
}
