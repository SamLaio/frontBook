import {setMetadata} from './ui-helpers.mjs';
import { spawn } from 'node:child_process';
import { chromium } from 'playwright';
import { mkdtemp, readFile, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createServer } from 'node:net';
import assert from 'node:assert/strict';

const source = JSON.parse(await readFile('test-results/long-book/long-book.frontbook', 'utf8'));
const single = structuredClone(source);
single.chapters = [{ ...source.chapters[0], title: '全書單章壓力案例', document: {
  type: 'doc', content: source.chapters.flatMap(chapter => structuredClone(chapter.document.content)),
} }];
function redirect(node) {
  for (const mark of node.marks ?? []) if (mark.type === 'link') mark.attrs.href = mark.attrs.href.replace(/^chapter:[^#]+/, 'chapter:chapter-0');
  node.content?.forEach(redirect);
}
redirect(single.chapters[0].document);
await writeFile('test-results/long-book/single.frontbook', JSON.stringify(single));
const reports = [];
for (const [name, book] of [['24-chapters', source], ['single-chapter', single]]) {
  const profile = await mkdtemp(join(tmpdir(), 'frontbook-long-'));
  await writeFile(join(profile, 'recovery.frontbook'), JSON.stringify(book));
  const probe = createServer(); await new Promise(resolve => probe.listen(0, '127.0.0.1', resolve));
  const port = probe.address().port; await new Promise(resolve => probe.close(resolve));
  const child = spawn('src-tauri/target/debug/frontbook.exe', [], { windowsHide: true, stdio: 'ignore',
    env: { ...process.env, FRONTBOOK_TEST_DATA_DIR: profile, WEBVIEW2_USER_DATA_FOLDER: join(profile, 'webview'), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` } });
  let browser;
  const result = { scenario: name, measurements: {}, errors: [] };
  try {
    const started = performance.now();
    for (let attempt = 0; attempt < 200; attempt++) {
      if (child.exitCode !== null) throw new Error('程式提前結束');
      try { browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`); break; }
      catch { await new Promise(resolve => setTimeout(resolve, 100)); }
    }
    assert.ok(browser);
    const page = browser.contexts()[0].pages().find(page => !page.url().startsWith('devtools:'));
    page.setDefaultTimeout(60000);
    page.on('pageerror', error => result.errors.push(error.message));
    await page.locator('#dialog[open]').waitFor();
    await page.locator('#dialog').getByRole('button', { name: '復原', exact: true }).click();
    const editor = page.locator('.ProseMirror');
    await editor.locator('p').first().waitFor();
    result.measurements.startRestoreMs = Math.round(performance.now() - started);
    assert.equal(await page.locator('#chapters li').count(), book.chapters.length);
    async function measure(label, action) {
      const start = performance.now(); await action();
      await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
      result.measurements[label] = Math.round(performance.now() - start);
    }
    const before = await editor.textContent();
    await editor.focus(); await page.keyboard.press('Control+End');
    await measure('insertMs', () => page.keyboard.insertText('長篇編輯驗證文字'));
    assert.ok((await editor.textContent()).includes('長篇編輯驗證文字'));
    await measure('undoMs', () => page.locator('#undo').click());
    assert.equal(await editor.textContent(), before);
    await measure('redoMs', () => page.locator('#redo').click());
    await measure('verticalMs', () => page.locator('#vertical').click());
    assert.equal(await editor.evaluate(node => getComputedStyle(node).writingMode), 'vertical-rl');
    await measure('previewMs', async () => {
      await page.locator('#preview').click();
      await page.locator('#preview-frame').contentFrame().locator('ruby').first().waitFor();
    });
    await measure('xhtmlMs', () => page.locator('#code').click());
    assert.ok((await page.locator('#source-code').textContent()).includes('長篇編輯驗證文字'));
    await page.locator('#design').click();
    await page.locator('#horizontal').click();
    if (book.chapters.length > 1) {
      await measure('lastChapterMs', () => page.locator('#chapters li button').last().click());
      assert.ok((await editor.textContent()).includes('第 24 章'));
    }
    await setMetadata(page,{title:'長篇壓力測試已驗證'});
    let saved;
    for (let attempt = 0; attempt < 200; attempt++) {
      saved = JSON.parse(await readFile(join(profile, 'recovery.frontbook'), 'utf8'));
      if (saved.metadata.title === '長篇壓力測試已驗證') break;
      await new Promise(resolve => setTimeout(resolve, 100));
    }
    assert.equal(saved.metadata.title, '長篇壓力測試已驗證');
    assert.equal(saved.chapters.length, book.chapters.length);
    const expected = structuredClone(book);
    expected.chapters[0].document.content.findLast(node => node.type === 'paragraph').content.push({ type: 'text', text: '長篇編輯驗證文字' });
    // ProseMirror 會合併相鄰文字；比對語意文字與所有未編輯章節。
    const plain = node => node.text ?? (node.content ?? []).map(plain).join('');
    assert.equal(plain(saved.chapters[0].document), plain(expected.chapters[0].document));
    for (let index = 1; index < saved.chapters.length; index++) assert.deepEqual(saved.chapters[index], book.chapters[index]);
    const session = await page.context().newCDPSession(page);
    await session.send('Performance.enable');
    result.runtime = (await session.send('Performance.getMetrics')).metrics.filter(metric => ['JSHeapUsedSize', 'Nodes', 'Documents'].includes(metric.name));
    await page.screenshot({ path: `test-results/long-book/${name}.png` });
    assert.deepEqual(result.errors, []);
    result.passed = true;
    await writeFile(`test-results/long-book/${name}-saved.frontbook`, JSON.stringify(saved));
  } catch (error) { result.passed = false; result.failure = String(error.stack ?? error); }
  finally {
    if (browser) await browser.close();
    if (child.exitCode === null) { child.kill(); await new Promise(resolve => child.once('exit', resolve)); }
    reports.push(result);
    await writeFile('test-results/long-book/desktop-results.json', JSON.stringify(reports, null, 2));
    console.log(JSON.stringify(result));
  }
}
assert.ok(reports.every(report => report.passed), '長篇測試有失敗，請檢查報告');
