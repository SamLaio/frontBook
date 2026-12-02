import { chromium } from 'playwright';
import { mkdir, writeFile } from 'node:fs/promises';

const browser = await chromium.connectOverCDP('http://127.0.0.1:9238');
try {
  const page = browser.contexts()[0].pages().find(page => !page.url().startsWith('devtools:'));
  if (process.argv.includes('--start')) {
    await page.evaluate(() => {
      window.__imeEvents = [];
      for (const type of ['keydown', 'keyup', 'compositionstart', 'compositionupdate', 'compositionend', 'beforeinput', 'input']) {
        document.querySelector('.ProseMirror').addEventListener(type, event => {
          window.__imeEvents.push({ type, time: performance.now(), key: event.key, code: event.code,
            composing: event.isComposing, data: event.data, inputType: event.inputType,
            text: document.querySelector('.ProseMirror').textContent });
        }, true);
      }
    });
  }
  const result = await page.evaluate(() => ({ text: document.querySelector('.ProseMirror').textContent,
    events: window.__imeEvents, active: document.activeElement?.getAttribute('aria-label') }));
  await mkdir('test-results', { recursive: true });
  await writeFile('test-results/ime-events.json', JSON.stringify(result, null, 2));
  console.log(JSON.stringify(result, null, 2));
} finally { await browser.close(); }
