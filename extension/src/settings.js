export const defaults = {
  autoConvert: false,
  theme: 'auto',
  toc: false,
  tocTitle: '目錄',
  enhance: true,
  highlight: true,
  math: true,
  mermaid: true,
  smartPunctuation: false,
  contentOnly: false,
  defaultStyle: true,
  accent: '',
  width: '',
  font: '',
  fontSize: '',
  lang: '',
};

export const markdownExtension = /\.(md|markdown|mdown|mkdn?|mdwn)$/i;

export function preferences(values, themes) {
  const result = { ...defaults };
  for (const [name, fallback] of Object.entries(defaults)) {
    if (typeof values[name] === typeof fallback) result[name] = values[name];
  }
  if (!themes.includes(result.theme)) result.theme = defaults.theme;
  return result;
}

// Retain the path for links into this document, but never carry the tab's
// credentials, query or fragment into the reader, clipboard or exported HTML.
export function sourceURL(url) {
  const source = new URL(url);
  if (!['http:', 'https:'].includes(source.protocol)) throw new Error('不支援的文件網址。');
  return source.origin + source.pathname;
}

export function sourceBase(url) {
  return new URL('.', sourceURL(url)).href;
}

export function renderRequest(source, settings) {
  const { autoConvert, ...options } = settings;
  for (const name of ['accent', 'width', 'font', 'fontSize', 'lang']) {
    if (!options[name]) delete options[name];
  }
  return {
    ...options,
    markdown: source.markdown,
    title: source.title || undefined,
    fallbackTitle: source.name.replace(markdownExtension, '') || 'Markdown',
    base: source.base && sourceBase(source.base),
  };
}

export function isMarkdownDocument(url, contentType) {
  const { protocol, pathname } = new URL(url);
  return (protocol === 'https:' || protocol === 'http:') && /\.md$/i.test(pathname)
    && ['text/plain', 'text/markdown'].includes(contentType.split(';')[0].trim().toLowerCase());
}

export function sourceName(url) {
  const last = new URL(url).pathname.split('/').pop();
  try { return decodeURIComponent(last); } catch { return last; }
}
