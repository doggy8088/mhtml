/** A safe file name from the page title. */
export function fileName(title) {
  const name = title.replace(/[\\/:*?"<>|\u0000-\u001f]+/g, ' ').trim().replace(/\s+/g, '-').slice(0, 80).replace(/^[.-]+|[.-]+$/g, '');
  return `${name || 'mhtml'}.html`;
}

/** Accept a user-selected file or a drop onto the Markdown editor. A slower
 * file read must not overwrite newer edits or reopen a dismissed document. */
export function bindMarkdownFile(open, input, editor, onRead, onError) {
  let revision = 0;
  const invalidate = () => { revision++; };
  async function read(file) {
    if (!file) return;
    const id = ++revision;
    try {
      const markdown = await file.text();
      if (id === revision) onRead(markdown, file.name);
    } catch (error) {
      if (id === revision) onError(error, file.name);
    }
  }
  open.addEventListener('click', () => input.click());
  input.addEventListener('change', () => {
    read(input.files[0]);
    input.value = ''; // allow selecting the same file again
  });
  editor.addEventListener('input', invalidate);
  editor.addEventListener('dragover', (event) => {
    if (event.dataTransfer.types.includes('Files')) event.preventDefault();
  });
  editor.addEventListener('drop', (event) => {
    if (!event.dataTransfer.files.length) return;
    event.preventDefault();
    read(event.dataTransfer.files[0]);
  });
  return invalidate;
}
