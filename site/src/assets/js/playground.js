// The "try it" section: text in, page out.
import { createDialogPreview, createInlinePreview } from './preview.js';

const TYPING_PAUSE = 250;
const $ = (id) => document.getElementById(id);
const fill = (text, values) => text.replace(/\{(\w+)\}/g, (_, key) => values[key]);
const size = (bytes) => (bytes < 1e6 ? `${Math.max(1, Math.round(bytes / 1000))} KB` : `${(bytes / 1e6).toFixed(1)} MB`);

/** Sends requests to the worker; one promise per request. */
function createClient() {
  const waiting = new Map();
  let worker = null;
  let count = 0;
  const failAll = (event) => {
    event.preventDefault?.();
    for (const { reject } of waiting.values()) reject(Object.assign(new Error(event.message || 'worker'), { stage: 'load' }));
    waiting.clear();
    worker.terminate();
    worker = null;
  };
  return (request) => {
    if (!worker) {
      worker = new Worker(new URL('./worker.js', import.meta.url), { type: 'module' });
      worker.addEventListener('error', failAll);
      worker.addEventListener('message', ({ data }) => {
        const { resolve, reject } = waiting.get(data.id);
        waiting.delete(data.id);
        if (data.page) resolve(data.page);
        else reject(Object.assign(new Error(data.error), { stage: data.stage }));
      });
    }
    return new Promise((resolve, reject) => {
      waiting.set(++count, { resolve, reject });
      worker.postMessage({ id: count, request });
    });
  };
}

/** A safe file name from the page title. */
export function fileName(title) {
  const name = title.replace(/[\\/:*?"<>|\u0000-\u001f]+/g, ' ').trim().replace(/\s+/g, '-').slice(0, 80).replace(/^[.-]+|[.-]+$/g, '');
  return `${name || 'mhtml'}.html`;
}

export function setUpPlayground(strings) {
  const [markdown, theme, toc, status] = [$('markdown'), $('theme'), $('toc'), $('status')];
  const actions = [$('full'), $('new-tab'), $('download')];
  const sample = markdown.defaultValue;
  const convert = createClient();
  const inline = createInlinePreview($('frames'), $('hero-page').title);
  const dialog = createDialogPreview($('dialog'), $('hero-page').title);
  let latest = null; // { key, result: Promise<page> } for the newest request
  let started = false;
  let loaded = false;
  let timer;

  function say(text, bad = false) {
    status.textContent = text;
    status.classList.toggle('bad', bad);
  }

  function explain(error) {
    console.error(error);
    say(fill(error.stage === 'load' ? strings.loadFailed : strings.failed, { reason: error.message }), true);
  }

  /** The page for what is in the form right now; converts only when it changed. */
  function currentPage() {
    const request = {
      markdown: markdown.value,
      theme: theme.value,
      toc: toc.checked,
      tocTitle: strings.contents,
      fallbackTitle: strings.untitled,
    };
    const key = JSON.stringify(request);
    if (latest?.key !== key) {
      const entry = { key, result: convert(request) };
      entry.result.catch(() => { if (latest === entry) latest = null; });
      latest = entry;
    }
    return latest.result;
  }

  async function update() {
    clearTimeout(timer);
    const empty = !markdown.value.trim();
    if (empty) {
      latest = null;
      inline.clear();
      for (const button of actions) button.disabled = true;
      say(strings.empty);
      return;
    }
    say(loaded ? strings.working : strings.loading);
    const result = currentPage();
    const { key } = latest;
    try {
      const page = await result;
      loaded = true;
      if (latest?.key !== key) return; // a newer request took over
      inline.show(page.html);
      for (const button of actions) button.disabled = false;
      const done = fill(strings.done, { size: size(new Blob([page.html]).size) });
      const lines = [...new Set(page.warnings.map(({ line }) => line))];
      const warning = lines.length ? ` ${fill(strings.warnings, { lines: lines.slice(0, 5).join(', '), marker: page.warnings[0].marker })}` : '';
      say(done + warning);
    } catch (error) {
      if (latest && latest.key !== key) return;
      for (const button of actions) button.disabled = true;
      explain(error);
    }
  }

  function changed() {
    if (!started) return;
    clearTimeout(timer);
    timer = setTimeout(update, TYPING_PAUSE);
  }

  async function openFull() {
    if (!markdown.value.trim()) return say(strings.empty);
    try {
      dialog.show(await currentPage());
    } catch (error) {
      explain(error);
    }
  }

  async function openTab() {
    // Open the tab right away: browsers only allow it during the click itself.
    const tab = open('', '_blank');
    if (!tab) return say(strings.blocked, true);
    try {
      const { html } = await currentPage();
      tab.opener = null;
      // The address is kept alive so that reloading the tab works.
      tab.location.replace(URL.createObjectURL(new Blob([html], { type: 'text/html;charset=utf-8' })));
    } catch (error) {
      tab.close();
      explain(error);
    }
  }

  async function download() {
    try {
      const page = await currentPage();
      const link = document.createElement('a');
      link.href = URL.createObjectURL(new Blob([page.html], { type: 'text/html;charset=utf-8' }));
      link.download = fileName(page.title);
      link.click();
      setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
      say(fill(strings.downloaded, { name: link.download }));
    } catch (error) {
      explain(error);
    }
  }

  function setText(text) {
    markdown.value = text;
    markdown.scrollTop = 0;
    update();
  }

  async function readFile(file) {
    if (!file) return;
    try {
      setText(await file.text());
    } catch (error) {
      console.error(error);
      say(fill(strings.fileFailed, { name: file.name, reason: error.message }), true);
    }
  }

  markdown.addEventListener('input', changed);
  theme.addEventListener('change', update);
  toc.addEventListener('change', update);
  $('full').addEventListener('click', openFull);
  $('new-tab').addEventListener('click', openTab);
  $('dialog-new-tab').addEventListener('click', openTab);
  $('download').addEventListener('click', download);
  $('restore').addEventListener('click', () => setText(sample));
  $('clear').addEventListener('click', () => { setText(''); markdown.focus(); });
  $('open-file').addEventListener('click', () => $('file').click());
  $('file').addEventListener('change', ({ target }) => {
    readFile(target.files[0]);
    target.value = ''; // so the same file can be chosen again
  });
  markdown.addEventListener('dragover', (event) => {
    if (event.dataTransfer.types.includes('Files')) event.preventDefault();
  });
  markdown.addEventListener('drop', (event) => {
    if (!event.dataTransfer.files.length) return;
    event.preventDefault();
    readFile(event.dataTransfer.files[0]);
  });
  $('bench').addEventListener('keydown', (event) => {
    if (event.key === 'Enter' && (event.ctrlKey || event.metaKey) && !event.isComposing) {
      event.preventDefault();
      openFull();
    }
  });

  // The converter is a 5 MB module: fetch it when the section comes near.
  $('bench').hidden = false;
  new IntersectionObserver((entries, observer) => {
    if (!entries.some((entry) => entry.isIntersecting)) return;
    observer.disconnect();
    started = true;
    update();
  }, { rootMargin: '50px' }).observe($('bench'));

  return {
    setTheme(name) {
      theme.value = name;
      if (started) update();
    },
  };
}
