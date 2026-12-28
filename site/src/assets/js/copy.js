// The copy buttons next to commands.

export function setUpCopyButtons(strings) {
  const toast = document.getElementById('toast');
  let timer;
  const say = (text) => {
    toast.textContent = text;
    clearTimeout(timer);
    timer = setTimeout(() => { toast.textContent = ''; }, 4000);
  };
  for (const button of document.querySelectorAll('[data-copy]')) {
    const code = button.previousElementSibling;
    button.hidden = false;
    button.addEventListener('click', async () => {
      try {
        await navigator.clipboard.writeText(code.textContent);
        say(strings.copied);
      } catch (error) {
        // No permission, or not a secure page: select the text and try the old way.
        console.warn('Clipboard unavailable:', error);
        getSelection().selectAllChildren(code);
        say(document.execCommand('copy') ? strings.copied : strings.copyFailed);
      }
    });
  }
}
