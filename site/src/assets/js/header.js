// Light/dark switch. No stored value means "follow the system"; switching back
// to what the system uses removes the stored value again.
// The inline script in layout.html applies the stored value before first paint.

const KEY = 'mhtml-scheme';
const root = document.documentElement;
const systemDark = matchMedia('(prefers-color-scheme: dark)');
const colors = { light: '#ffe14d', dark: '#1c1744' };

function apply(scheme) {
  if (scheme) root.dataset.scheme = scheme;
  else delete root.dataset.scheme;
  for (const meta of document.querySelectorAll('meta[name="theme-color"]')) {
    meta.content = colors[scheme ?? (meta.media.includes('dark') ? 'dark' : 'light')];
  }
}

function setUpScheme() {
  const button = document.getElementById('scheme');
  button.hidden = false;
  apply(root.dataset.scheme);
  button.addEventListener('click', () => {
    const system = systemDark.matches ? 'dark' : 'light';
    const next = (root.dataset.scheme ?? system) === 'dark' ? 'light' : 'dark';
    const stored = next === system ? undefined : next;
    apply(stored);
    try {
      if (stored) localStorage.setItem(KEY, stored);
      else localStorage.removeItem(KEY);
    } catch (error) {
      console.warn('Color scheme preference not saved:', error);
    }
  });
  addEventListener('storage', ({ key, newValue }) => {
    if (key === KEY) apply(newValue === 'light' || newValue === 'dark' ? newValue : undefined);
  });
}

function setUpHeader() {
  // The header has the color of the front page, and turns plain below it.
  // One pixel more than its height: links to a section stop where the two just touch.
  const header = document.getElementById('header');
  new IntersectionObserver(([entry]) => {
    header.classList.toggle('past-hero', !entry.isIntersecting);
  }, {
    rootMargin: `-${header.offsetHeight + 1}px 0px 0px`,
  }).observe(document.getElementById('hero'));

  // No fade while the page opens at a section further down.
  addEventListener('load', () => setTimeout(() => header.classList.add('fades'), 300));
}

setUpScheme();
setUpHeader();
