// Gist Raw disallows image URLs, including the data: backgrounds embedded in
// exported HTML. Render the packaged cover and borders as decorative vectors.
// A shadow tree keeps the SVG gradient and pattern IDs local to each picture.
const originals = new Map();
function picture(name, side, repeat) {
  const host = document.createElement('span');
  host.className = 'mhtml-art mhtml-art-' + side;
  host.setAttribute('aria-hidden', 'true');
  if (!originals.has(name)) {
    originals.set(name, new DOMParser().parseFromString(MHTML_ART[name], 'image/svg+xml').documentElement);
  }
  const svg = originals.get(name).cloneNode(true);
  if (repeat) {
    const { width, height } = svg.viewBox.baseVal;
    const pattern = document.createElementNS(svg.namespaceURI, 'pattern');
    pattern.id = 'tile';
    pattern.setAttribute('patternUnits', 'userSpaceOnUse');
    pattern.setAttribute('width', width);
    pattern.setAttribute('height', height);
    pattern.append(...svg.childNodes);
    // An odd number of repeats centers the middle tile. 101 covers an 8K
    // screen at the smallest border height, without a resize listener.
    const strip = document.createElementNS(svg.namespaceURI, 'rect');
    strip.setAttribute('width', '100%');
    strip.setAttribute('height', '100%');
    strip.setAttribute('fill', 'url(#tile)');
    svg.setAttribute('viewBox', '0 0 ' + width * 101 + ' ' + height);
    svg.setAttribute('preserveAspectRatio', 'xMidYMid slice');
    svg.append(pattern, strip);
  } else if (name === 'tiles') svg.setAttribute('preserveAspectRatio', 'xMinYMid slice');
  svg.style.cssText = 'display:block;width:100%;height:100%';
  host.attachShadow({ mode: 'open' }).append(svg);
  return host;
}

export function decorateRaw(root) {
  for (const item of root.querySelectorAll('span.mhtml-art')) item.remove();
  const style = root.querySelector('head > #mhtml-custom-theme');
  if (!style) return;
  let css = style.textContent;
  function add(selector, side, name) {
    // Retain the built-in theme's responsive sizes, spacing and print rules.
    css = css.replaceAll(selector + '::' + side, selector + ' > .mhtml-art-' + side);
    for (const parent of root.querySelectorAll(selector)) {
      // A generated document title can also be the first child.
      if (parent.querySelector(':scope > .mhtml-art-' + side)) continue;
      const item = picture(name, side, selector === 'body');
      const bar = selector === 'body' && parent.querySelector(':scope > nav.mhtml-reader');
      if (side === 'after') parent.append(item);
      else if (bar) bar.after(item);
      else parent.prepend(item);
    }
  }
  if (root.dataset.theme === 'airmail') {
    add('.air-cover', 'before', 'air-label');
    add('.air-cover', 'after', 'air-stamp');
    add('hr', 'before', 'air-plane');
  } else if (root.dataset.theme === 'majolica') {
    add('body', 'before', 'tiles');
    add('body', 'after', 'tiles');
    add('.markdown-body > h1:first-child', 'after', 'tiles');
    add('.markdown-body > h1.doc-title', 'after', 'tiles');
    add('.markdown-body h2:not([class*="icon-"])', 'before', 'tiles');
    add('hr', 'before', 'tiles');
  } else if (root.dataset.theme === 'night-market') {
    add('body', 'before', 'nm-lanterns');
    add('body', 'after', 'nm-stalls');
  }
  style.textContent = css;
}
