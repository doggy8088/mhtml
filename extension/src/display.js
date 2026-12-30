import { enhance, renderDiagrams } from 'mhtml:interactions';

function scrollToId(doc, fragment) {
  let id;
  try { id = decodeURIComponent(fragment.slice(1)); } catch { return; }
  const target = id ? doc.getElementById(id) : doc.documentElement;
  target?.scrollIntoView();
}

// Only mhtml's sanitized output enters the DOM. Discard executable scripts,
// including the CLI's own copies. Keep the inert data block used by Ondine.
export function display(doc, html, signal) {
  const preview = html.replace('<head>', '<head><meta name="referrer" content="no-referrer">');
  const parsed = new DOMParser().parseFromString(preview, 'text/html');
  const interactive = parsed.querySelector('script#mhtml-enhance-js');
  const mermaid = parsed.querySelector('script#mhtml-mermaid-runtime');
  for (const script of parsed.querySelectorAll('script:not([type="application/octet-stream"])')) script.remove();
  const root = doc.adoptNode(parsed.documentElement);
  root.setAttribute('data-mhtml-reader', '');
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
