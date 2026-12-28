// The front page: the header that sits on it, and the theme picker.

export function setUpHero(onTheme) {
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

  // A new page loads behind the old one and then fades in, so nothing blinks.
  const pages = document.getElementById('hero-pages');
  const picker = document.getElementById('picker');
  let next = null;

  function show(theme) {
    next?.remove();
    const frame = pages.querySelector('.shown').cloneNode();
    next = frame;
    frame.classList.remove('shown');
    frame.src = frame.src.replace(/(\/demo\/(?:zh-TW|en)-).+\.html$/, `$1${theme}.html`);
    frame.addEventListener('load', async () => {
      if (next !== frame) return; // another theme was picked meanwhile
      next = null;
      const old = pages.querySelectorAll('.shown');
      frame.classList.add('shown');
      await Promise.allSettled(frame.getAnimations().map((animation) => animation.finished));
      for (const page of old) page.remove();
    }, { once: true });
    pages.append(frame);
  }

  picker.hidden = false;
  picker.addEventListener('change', ({ target }) => {
    show(target.value);
    onTheme(target.value);
  });
  // A reload may restore an earlier choice.
  const chosen = picker.querySelector(':checked');
  if (chosen && chosen.value !== 'airmail') chosen.dispatchEvent(new Event('change', { bubbles: true }));
}
