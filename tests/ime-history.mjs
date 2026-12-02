import { chromium } from 'playwright';
import assert from 'node:assert/strict';

const browser = await chromium.launch({ headless: true });
try {
  const page = await browser.newPage();
  await page.goto('http://127.0.0.1:5173');
  const editor = page.locator('.ProseMirror');
  await editor.focus();
  await page.keyboard.press('Control+End');
  const original = await editor.textContent();
  const session = await page.context().newCDPSession(page);
  await session.send('Input.imeSetComposition', { text: 'L', selectionStart: 1, selectionEnd: 1 });
  await page.waitForTimeout(1000); // 重現真實候選停留，超過一般輸入合併門檻。
  await session.send('Input.insertText', { text: '六' });
  await page.keyboard.press('Control+z');
  assert.equal(await editor.textContent(), original, '組字提交後一次復原不可留下英文字碼');
  await page.keyboard.press('Control+y');
  assert.equal(await editor.textContent(), original + '六');
  let expected = original + '六';
  for (let index = 0; index < 20; index++) {
    await session.send('Input.imeSetComposition', { text: 'S', selectionStart: 1, selectionEnd: 1 });
    await session.send('Input.insertText', { text: '你' });
    expected += '你';
    assert.equal(await editor.textContent(), expected);
    await page.keyboard.press('Control+z');
    assert.equal(await editor.textContent(), expected.slice(0, -1));
    await page.keyboard.press('Control+y');
    assert.equal(await editor.textContent(), expected);
  }
  await session.send('Input.imeSetComposition', { text: 'S', selectionStart: 1, selectionEnd: 1 });
  await session.send('Input.imeSetComposition', { text: '', selectionStart: 0, selectionEnd: 0 });
  assert.equal(await editor.textContent(), expected, '取消組字不能留下英文字碼');
  console.log('瀏覽器原生組字：長時間候選→提交→一次復原／重做通過。');
} finally { await browser.close(); }
