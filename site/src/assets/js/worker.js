// Converts off the main thread, so typing and scrolling stay smooth.
import { createConverterLoader } from './converter.js';

const getConverter = createConverterLoader(new URL('../mhtml.wasm', import.meta.url));

addEventListener('message', async ({ data: { id, request } }) => {
  let stage = 'load';
  try {
    const convert = await getConverter();
    stage = 'convert';
    postMessage({ id, page: convert(request) });
  } catch (error) {
    console.error(error);
    postMessage({ id, error: error.message, stage });
  }
});
