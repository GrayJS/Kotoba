import { SOURCE_LANGUAGES, type AppState } from './shared';

export const seconds = (ms: number) => (ms ? (ms / 1000).toFixed(1) + 's' : '—');

export const bytes = (value: number) =>
  value < 1024
    ? value + ' B'
    : value < 1024 ** 2
      ? (value / 1024).toFixed(1) + ' KB'
      : value < 1024 ** 3
        ? (value / 1024 ** 2).toFixed(1) + ' MB'
        : (value / 1024 ** 3).toFixed(2) + ' GB';

export function sourceLabel(state: AppState): string {
  if (state.languages.source !== 'auto') return SOURCE_LANGUAGES[state.languages.source];
  const detected = state.subtitle?.sourceLanguage;
  return detected
    ? `自动 · ${SOURCE_LANGUAGES[detected as keyof typeof SOURCE_LANGUAGES] || detected}`
    : '自动检测';
}
