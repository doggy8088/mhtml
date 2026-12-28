import { setUpCopyButtons } from './copy.js';
import { setUpHero } from './hero.js';
import { setUpPlayground } from './playground.js';
import { setUpScheme } from './scheme.js';

const strings = JSON.parse(document.getElementById('strings').textContent);

setUpScheme();
setUpCopyButtons(strings);
const playground = setUpPlayground(strings);
// The "try it" section follows the theme picked on the front page.
setUpHero((theme) => playground.setTheme(theme));
