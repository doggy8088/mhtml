// Shows generated pages in sandboxed frames. A frame has its own origin, so it
// can neither reach this site nor be reached from here: a small script added to
// the copy on display (never to the page people download) reports back instead.

const SANDBOX = 'allow-scripts allow-popups allow-popups-to-escape-sandbox allow-downloads';

function helper(scrollTop) {
  return `<script>
(() => {
  const tell = (message) => parent.postMessage({ mhtml: message, top: scrollY }, '*');
  addEventListener('keydown', (event) => { if (event.key === 'Escape' && !event.defaultPrevented) tell('escape'); });
  addEventListener('scroll', () => tell('scroll'), { passive: true });
  addEventListener('click', (event) => {
    const link = event.target.closest('a[href]');
    if (!link) return;
    const href = link.getAttribute('href');
    if (href.startsWith('#')) {
      // Browsers disagree on "#part" once the page's address is revoked.
      event.preventDefault();
      if (href === '#') scrollTo({ top: 0 });
      else document.getElementById(decodeURIComponent(href.slice(1)))?.scrollIntoView();
    } else {
      link.target = '_blank';
      link.rel = 'noopener';
    }
  });
  // Chrome and Firefox may finish loading before the frame has a size, and then
  // ignore the scroll: repeat it until it worked, or the page is shorter now.
  const top = ${Number(scrollTop) || 0};
  const restore = (tries) => {
    scrollTo({ top, behavior: 'instant' });
    const { scrollHeight } = document.documentElement;
    const atEnd = scrollHeight > innerHeight && scrollY + innerHeight >= scrollHeight - 1;
    if (tries && scrollY < top - 1 && !atEnd) setTimeout(restore, 16, tries - 1);
    else tell('ready');
  };
  addEventListener('load', () => restore(20));
})();
</script>`;
}

function createFrame(title) {
  const frame = document.createElement('iframe');
  frame.title = title;
  frame.setAttribute('sandbox', SANDBOX);
  frame.allow = 'clipboard-write';
  return frame;
}

// Loaded from a blob: address rather than srcdoc, which would resolve relative
// addresses against this site: "#part" would load the site into the frame, and
// "images/a.png" would tell the server a file name.
function display(frame, html, scrollTop = 0) {
  const end = html.lastIndexOf('</body>');
  const page = new Blob([html.slice(0, end), helper(scrollTop), html.slice(end)], { type: 'text/html;charset=utf-8' });
  const address = URL.createObjectURL(page);
  frame.addEventListener('load', () => URL.revokeObjectURL(address), { once: true });
  frame.src = address;
}

function listen(isSource, handlers) {
  addEventListener('message', ({ source, data }) => {
    if (isSource(source) && Object.hasOwn(handlers, data?.mhtml)) handlers[data.mhtml](data);
  });
}

/** The preview next to the editor. New pages load behind the old one, so it does not blink. */
export function createInlinePreview(container, title) {
  let shown = null;
  let next = null;
  let top = 0;
  listen((source) => source === shown?.contentWindow, { scroll: (data) => { top = Number(data.top) || 0; } });
  listen((source) => source === next?.contentWindow, {
    ready: () => {
      shown?.remove();
      shown = next;
      next = null;
      shown.classList.add('shown');
    },
  });
  return {
    show(html) {
      next?.remove();
      next = createFrame(title);
      display(next, html, top);
      container.append(next);
    },
    clear() {
      container.replaceChildren();
      shown = next = null;
      top = 0;
    },
  };
}

/** The almost full-screen preview. Escape closes it wherever the focus is. */
export function createDialogPreview(dialog, title) {
  let frame = null;
  listen((source) => source === frame?.contentWindow, { escape: () => dialog.close() });
  dialog.querySelector('#dialog-close').addEventListener('click', () => dialog.close());
  dialog.addEventListener('close', () => {
    frame?.remove();
    frame = null;
  });
  return {
    show(page) {
      dialog.querySelector('#dialog-title').textContent = page.title;
      frame?.remove();
      frame = createFrame(title);
      display(frame, page.html);
      dialog.append(frame);
      if (!dialog.open) dialog.showModal();
    },
  };
}
