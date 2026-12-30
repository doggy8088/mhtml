import { api, themes } from './api.js';
import css from './theme-picker.css';

export const themeLabels = {
  auto: '跟隨系統', light: '淺色', dark: '深色',
  airmail: '航空信', majolica: '花磚', 'night-market': '夜市',
};

// The same picker lives on extension pages and inside the Raw toolbar's
// shadow root. Storage changes drive all three previews, including this one.
export function themePicker(container, onError) {
  container.className = 'theme-picker';
  container.setAttribute('role', 'group');
  container.setAttribute('aria-label', '切換閱讀主題');
  const style = document.createElement('style');
  style.textContent = css;
  const label = document.createElement('label');
  const select = document.createElement('select');
  select.setAttribute('aria-label', '閱讀主題');
  for (const name of themes) {
    const option = document.createElement('option');
    option.value = name;
    option.textContent = themeLabels[name];
    select.append(option);
  }
  const caption = document.createElement('span');
  caption.setAttribute('aria-hidden', 'true');
  label.append(caption, select);

  function step(event, direction) {
    const index = (select.selectedIndex + direction + themes.length) % themes.length;
    choose(event, themes[index]);
  }
  function arrow(direction, title) {
    const button = document.createElement('button');
    button.type = 'button';
    button.title = title;
    button.setAttribute('aria-label', title);
    button.addEventListener('click', (event) => step(event, direction));
    return button;
  }
  const previous = arrow(-1, '上一個主題');
  const next = arrow(1, '下一個主題');
  container.append(style, previous, label, next);
  container.addEventListener('keydown', (event) => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey || event.isComposing) return;
    if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') return;
    event.preventDefault();
    step(event, event.key === 'ArrowLeft' ? -1 : 1);
  });
  select.addEventListener('change', (event) => choose(event, select.value));

  let current;
  function show(theme) {
    select.value = theme;
    label.dataset.swatch = theme;
    caption.textContent = themeLabels[theme];
  }
  async function choose(event, theme) {
    // Only a real user action on a web page can change extension preferences.
    const fromPage = container.getRootNode() !== document;
    if (select.disabled || (fromPage && !event.isTrusted) || !themes.includes(theme)) {
      select.value = current;
      return;
    }
    show(theme);
    try {
      // Saving the entire preferences object here would overwrite unrelated edits.
      await api.storage.local.set({ theme });
    } catch (error) {
      show(current);
      onError('無法儲存閱讀主題。' + error.message);
    }
  }

  previous.disabled = select.disabled = next.disabled = true;
  return function sync({ theme, contentOnly }, original = false) {
    current = theme;
    show(theme);
    previous.disabled = select.disabled = next.disabled = contentOnly || original;
    container.setAttribute('aria-disabled', String(select.disabled));
    if (contentOnly) caption.textContent = '只顯示內容';
    label.title = contentOnly ? '請先在偏好設定取消勾選「只顯示內容」'
      : original ? '請切回美化版再切換主題' : '切換閱讀主題並儲存為偏好設定';
  };
}
