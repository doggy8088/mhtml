import { setUpCopyButtons } from './copy.js';
import { setUpPlayground } from './playground.js';
import { setUpScheme } from './scheme.js';

const strings = JSON.parse(document.getElementById('strings').textContent);

setUpScheme();
setUpCopyButtons(strings);
const playground = setUpPlayground(strings);

// The theme picker on the front page; the "try it" section follows along.
const heroPage = document.getElementById('hero-page');
const picker = document.getElementById('picker');
picker.hidden = false;
picker.addEventListener('change', ({ target }) => {
  heroPage.src = heroPage.src.replace(/(\/demo\/(?:zh-TW|en)-).+\.html$/, `$1${target.value}.html`);
  playground.setTheme(target.value);
});
// A reload may restore an earlier choice.
const chosen = picker.querySelector(':checked');
if (chosen && chosen.value !== 'airmail') chosen.dispatchEvent(new Event('change', { bubbles: true }));
