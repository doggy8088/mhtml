import { defaults, preferences } from './settings.js';

export const api = globalThis.browser ?? globalThis.chrome;
export const themes = MHTML_THEMES;

export async function settings() {
  return preferences(await api.storage.local.get(defaults), themes);
}

export async function send(type, data) {
  const reply = await api.runtime.sendMessage({ type, data });
  if (!reply || reply.error) throw new Error(reply?.error || '無法連線至 mhtml，請重新整理頁面。');
  return reply.result;
}
