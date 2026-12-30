import { markdownExtension, sourceBase, sourceName } from './settings.js';

export function markdownURL(href) {
  const url = new URL(href);
  if (url.username || url.password || !markdownExtension.test(sourceName(url))) return false;
  if (['https://github.com', 'https://gist.github.com'].includes(url.origin)) {
    return /^\/[^/]+\/[^/]+\/raw\/.+/.test(url.pathname);
  }
  if (url.origin === 'https://gist.githubusercontent.com') return url.pathname.includes('/raw/');
  return url.origin === 'https://raw.githubusercontent.com';
}

// Firefox applies Gist's connect-src to requests in a content script, including
// the redirect to gist.githubusercontent.com. Only fetch the selected Gist
// from the extension, never an arbitrary URL supplied in a message.
export function gistRawURL(page, raw) {
  const from = new URL(page);
  const url = new URL(raw);
  const [, owner, id] = from.pathname.split('/');
  if (from.origin !== 'https://gist.github.com' || !/^[\da-f]+$/i.test(id)
      || !['https://gist.github.com', 'https://gist.githubusercontent.com'].includes(url.origin)
      || !url.pathname.startsWith('/' + owner + '/' + id + '/raw/') || !markdownURL(raw)) {
    throw new Error('無法確認 Gist 的原始檔位置。');
  }
  return 'https://gist.githubusercontent.com' + url.pathname;
}

// Fetch only a GitHub Raw action, never a link inside someone’s Markdown.
// Starting on the site keeps signed-in access to private repositories.
export async function rawSource(href) {
  if (!markdownURL(href)) throw new Error('找不到 Markdown 原始檔。');
  const response = await fetch(href, { referrerPolicy: 'no-referrer' });
  if (!response.ok) throw new Error('無法讀取原始檔，HTTP ' + response.status);
  const type = response.headers.get('content-type')?.split(';')[0].trim().toLowerCase();
  if (!['text/plain', 'text/markdown', 'text/x-markdown'].includes(type)) {
    throw new Error('回應不是 Markdown，請確認原始檔的讀取權限。');
  }
  return { markdown: await response.text(), name: sourceName(href), base: sourceBase(response.url) };
}

// The active repository tab can also be a code of conduct, security policy, etc.
// Use the exact path and revision listed by GitHub, including nested .github/ files.
export function overviewURL(payload, page, tab) {
  const route = payload?.codeViewRepoRoute;
  const file = route?.overview?.overviewFiles?.find((entry) => entry.tabName === tab);
  const repo = payload?.codeViewLayoutRoute?.repo;
  const revision = route?.refInfo?.currentOid;
  if (!file || !repo || !revision || !markdownExtension.test(file.path)) return;
  const prefix = '/' + repo.ownerLogin + '/' + repo.name;
  if (page.pathname.replace(/\/$/, '') !== prefix && !page.pathname.startsWith(prefix + '/tree/')) return;
  const path = file.path.split('/').map(encodeURIComponent).join('/');
  return new URL(prefix + '/raw/' + encodeURIComponent(revision) + '/' + path, page).href;
}
