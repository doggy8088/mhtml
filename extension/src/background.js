import { createConverterLoader } from '../../site/src/assets/js/converter.js';
import { api, themes } from './api.js';
import { preferences, renderRequest, sourceURL } from './settings.js';
import { gistRawURL, rawSource } from './github-source.js';

// This disposable cache can disappear between any two messages.
const getConverter = createConverterLoader(api.runtime.getURL('mhtml.wasm'));
async function render({ source, options }) {
  const convert = await getConverter();
  return convert(renderRequest(source, preferences(options, themes)));
}

async function openReader(source) {
  if (source.base) source.base = sourceURL(source.base);
  // The address bar, history and persistent preferences never get the Markdown.
  const tab = await api.tabs.create({ url: api.runtime.getURL('reader.html') });
  await api.storage.session.set({ ['document:' + tab.id]: source });
}

api.tabs.onRemoved.addListener(async (id) => {
  await api.storage.session.remove('document:' + id);
});
api.action.onClicked.addListener(async () => {
  await api.runtime.openOptionsPage();
});

api.runtime.onMessage.addListener((message, sender, respond) => {
  if (sender.id !== api.runtime.id) return;
  (async () => {
    try {
      switch (message.type) {
        case 'render':
          respond({ result: await render(message.data) });
          break;
        case 'open':
          await openReader(message.data);
          respond({ result: true });
          break;
        case 'gist':
          await openReader(await rawSource(gistRawURL(sender.url, message.data)));
          respond({ result: true });
          break;
        case 'options':
          await api.runtime.openOptionsPage();
          respond({ result: true });
          break;
        default:
          respond({ error: '無法辨識的操作。' });
      }
    } catch (error) {
      respond({ error: error.message });
    }
  })();
  return true;
});
