import {preferences} from './preferences';
type Theme = 'day' | 'book' | 'night';
const storageKey = 'frontbook.theme';

export function themePreview(frame: HTMLIFrameElement) {
  if (!frame.srcdoc) return;
  const doc = new DOMParser().parseFromString(frame.srcdoc, 'text/html');
  doc.getElementById('interface-theme')?.remove();
  const colors = getComputedStyle(document.documentElement);
  const style = doc.createElement('style');
  style.id = 'interface-theme';
  style.textContent = `html,body{background:${colors.getPropertyValue('--paper')};color:${colors.getPropertyValue('--text')};color-scheme:${document.documentElement.dataset.theme === 'night' ? 'dark' : 'light'}}a{color:${colors.getPropertyValue('--link')}}::selection{background:${colors.getPropertyValue('--selection')}}`;
  doc.head.insertBefore(style,doc.head.querySelector('style'));
  frame.srcdoc = doc.documentElement.outerHTML;
}

export function initializeTheme(select: HTMLSelectElement, frame: HTMLIFrameElement) {
  let theme: Theme = 'book';
  try { const saved=preferences.getItem(storageKey); if (saved === 'night' || saved === 'day') theme = saved; } catch { /* 儲存不可用時仍可切換。 */ }
  const apply = (value: Theme) => {
    document.documentElement.dataset.theme = value;
    select.value = value;
    themePreview(frame);
  };
  apply(theme);
  select.addEventListener('change', () => {
    const value: Theme = select.value === 'night' ? 'night' : select.value === 'day' ? 'day' : 'book';
    apply(value);
    try { preferences.setItem(storageKey, value); } catch { /* 不影響書籍存檔。 */ }
  });
}
