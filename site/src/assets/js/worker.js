// Converts off the main thread, so typing and scrolling stay smooth.
import { createConverter } from './converter.js';

let converter;

async function load() {
  const response = await fetch(new URL('../mhtml.wasm', import.meta.url));
  if (!response.ok) throw new Error(`HTTP ${response.status}`);
  return createConverter(await WebAssembly.compile(await response.arrayBuffer()));
}

addEventListener('message', async ({ data: { id, request } }) => {
  let stage = 'load';
  try {
    converter ??= load();
    const convert = await converter;
    stage = 'convert';
    postMessage({ id, page: convert(request) });
  } catch (error) {
    if (stage === 'load') converter = undefined; // so the next request tries again
    console.error(error);
    postMessage({ id, error: error.message, stage });
  }
});
