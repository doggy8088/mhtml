// Runs the mhtml library (WebAssembly) and turns its replies into objects.
// The request and reply formats are described in site/wasm/src/lib.rs.
// No DOM here, so the tests run this file in Node as is.

const encoder = new TextEncoder();
const decoder = new TextDecoder();
const HEADER = 8;

export class ConversionError extends Error {
  name = 'ConversionError';
}

/** `module` is a compiled WebAssembly.Module. */
export function createConverter(module) {
  let exports = null;

  function instance() {
    exports ??= new WebAssembly.Instance(module, {}).exports;
    return exports;
  }

  function run(request) {
    const { memory, alloc, convert, release } = instance();
    const input = alloc(request.length);
    new Uint8Array(memory.buffer, input, request.length).set(request);
    const reply = convert(input, request.length);
    // Growing the memory replaces its buffer, so look at it only afterwards.
    const header = new DataView(memory.buffer, reply, HEADER);
    const failed = header.getUint32(0, true) !== 0;
    const length = header.getUint32(4, true);
    const body = decoder.decode(new Uint8Array(memory.buffer, reply + HEADER, length));
    release(reply, HEADER + length);
    if (failed) throw new ConversionError(body);
    return body;
  }

  return function convert({ markdown, theme, toc = false, tocTitle = '', fallbackTitle = '' }) {
    const fields = [theme, toc ? '1' : '0', tocTitle, fallbackTitle];
    let body;
    try {
      body = run(encoder.encode([...fields, markdown].join('\0')));
    } catch (error) {
      // A trap leaves the instance in an unknown state; start afresh next time.
      if (!(error instanceof ConversionError)) exports = null;
      throw error;
    }
    const titleEnd = body.indexOf('\0');
    const warningsEnd = body.indexOf('\0', titleEnd + 1);
    const warnings = body.slice(titleEnd + 1, warningsEnd);
    return {
      title: body.slice(0, titleEnd),
      warnings: warnings.split('\n').filter(Boolean).map((entry) => {
        const colon = entry.indexOf(':');
        return { line: Number(entry.slice(0, colon)), marker: entry.slice(colon + 1) };
      }),
      html: body.slice(warningsEnd + 1),
    };
  };
}
