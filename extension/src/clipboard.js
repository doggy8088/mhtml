// Editors don't receive the reader's stylesheets. Inline only the properties
// needed for text and tables, leaving the destination in charge of page layout.
function inlineTheme(main, article, fragment) {
  const doc = main.ownerDocument;
  const style = (element) => doc.defaultView.getComputedStyle(element);
  const body = style(main);
  for (const key of ['fontFamily', 'fontSize', 'lineHeight', 'color']) fragment.style[key] = body[key];
  fragment.style.backgroundColor = body.getPropertyValue('--mhtml-bg') || style(doc.body).backgroundColor;

  // Match the elements before removing the interactive controls from the copy.
  function inline(selector, properties) {
    const copies = article.querySelectorAll(selector);
    main.querySelectorAll(selector).forEach((element, index) => {
      const computed = style(element);
      for (const key of properties) copies[index].style[key] = computed[key];
    });
  }
  inline('h1,h2,h3,h4,h5,h6', ['color', 'fontFamily', 'fontSize', 'fontWeight', 'lineHeight', 'borderBottom']);
  inline('a,pre code span', ['color']);
  inline('blockquote', ['color', 'borderLeft', 'paddingLeft']);
  inline('code,pre,kbd', ['color', 'backgroundColor', 'fontFamily', 'fontSize', 'padding', 'whiteSpace']);
  inline('table', ['borderCollapse', 'borderSpacing']);
  inline('tr', ['backgroundColor']);
  inline('td,th', ['textAlign', 'backgroundColor', 'borderTop', 'borderRight', 'borderBottom', 'borderLeft', 'padding']);
}

// Copy the sanitized article, never the standalone download with its scripts
// and embedded modules. A detached document won't load another set of images.
function richText(doc, base) {
  const main = doc.querySelector('main.markdown-body');
  const detached = doc.implementation.createHTMLDocument('');
  const article = detached.importNode(main, true);
  const fragment = detached.createElement('div');
  fragment.lang = doc.documentElement.lang;
  // "只顯示內容" deliberately has no theme, even when the reader uses dark mode.
  if (doc.head.querySelector('style[id^="mhtml-"]')) inlineTheme(main, article, fragment);

  // Sort buttons wrap the actual column labels. Keep the labels and current
  // row order, but never touch the live table or the original Markdown.
  for (const sort of article.querySelectorAll('button.th-sort')) sort.replaceWith(...sort.childNodes);
  for (const box of article.querySelectorAll('input[type=checkbox]')) box.replaceWith(box.checked ? '[x] ' : '[ ] ');
  for (const node of article.querySelectorAll(
    'script,button,input,.table-tools,.col-resize,.code-lang,.h-anchor,.doc-meta,.mhtml-art,[hidden]',
  )) node.remove();
  for (const svg of article.querySelectorAll('.mermaid-rendered svg')) {
    const image = detached.createElement('img');
    image.alt = svg.querySelector('title')?.textContent || 'Mermaid';
    image.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(new XMLSerializer().serializeToString(svg));
    svg.replaceWith(image);
  }

  // Browsers absolutize clipboard HTML against the copying tab, including its
  // query string for #links. Use the clean source URL even for fragments.
  for (const key of ['href', 'src', 'cite']) {
    for (const node of article.querySelectorAll('[' + key + ']')) {
      const value = node.getAttribute(key);
      if (value.startsWith('data:')) continue;
      try { node.setAttribute(key, new URL(value, base).href); }
      catch {
        // Pasted and local notes have no source URL. Keep the visible label
        // instead of generating a link to a private extension resource.
        if (key === 'src') node.replaceWith(node.alt);
        else node.removeAttribute(key);
      }
    }
  }
  while (article.firstChild) fragment.append(article.firstChild);
  return fragment.outerHTML;
}

// HTTP and some sandboxed Raw responses do not expose the async Clipboard API.
// Handle just this copy operation without selecting or changing the user's text.
function copyEvent(markdown, html) {
  let handled = false;
  function write(event) {
    if (!event.clipboardData) return;
    if (html) event.clipboardData.setData('text/html', html);
    event.clipboardData.setData('text/plain', markdown);
    event.preventDefault();
    handled = true;
  }
  document.addEventListener('copy', write, true);
  try {
    if (!document.execCommand('copy') || !handled) throw new Error('Copy unavailable');
  } finally {
    document.removeEventListener('copy', write, true);
  }
}

async function writeClipboard(markdown, html) {
  try {
    if (!html) return await navigator.clipboard.writeText(markdown);
    // One item, rich representation first for applications that use type order.
    await navigator.clipboard.write([new ClipboardItem({
      'text/html': new Blob([html], { type: 'text/html' }),
      'text/plain': new Blob([markdown], { type: 'text/plain' }),
    })]);
  } catch {
    copyEvent(markdown, html);
  }
}

// Read the visible document at click time. The original view returns null.
export function bindCopy(button, { markdown, base }, currentDocument) {
  const feedback = document.createElement('output');
  feedback.className = 'copy-status';
  button.after(feedback);
  button.title = '美化版同時複製格式與 Markdown，原文只複製 Markdown';
  let timer;
  button.addEventListener('click', async (event) => {
    if (!event.isTrusted || button.disabled || button.hasAttribute('aria-busy')) return;
    clearTimeout(timer);
    feedback.textContent = '';
    button.setAttribute('aria-busy', 'true');
    try {
      const doc = currentDocument();
      await writeClipboard(markdown, doc && richText(doc, base));
      feedback.textContent = doc ? '已複製美化版與 Markdown 原文' : '已複製 Markdown 原文';
    } catch {
      feedback.textContent = '複製失敗，請確認瀏覽器允許寫入剪貼簿。';
    } finally {
      button.removeAttribute('aria-busy');
      timer = setTimeout(() => { feedback.textContent = ''; }, 3000);
    }
  });
}
