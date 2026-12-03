import {setTheme} from './ui-helpers.mjs';
import { spawn } from 'node:child_process';
import { chromium } from 'playwright';
import { createServer } from 'node:net';
import { mkdtemp, readFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import assert from 'node:assert/strict';

const executable = resolve(process.env.FRONTBOOK_RELEASE_EXE ?? `release/${JSON.parse(await readFile('package.json','utf8')).version}/frontbook.exe`);
const profile = await mkdtemp(join(tmpdir(), 'frontbook-release-'));
const probe = createServer();
await new Promise(resolve => probe.listen(0, '127.0.0.1', resolve));
const port = probe.address().port;
await new Promise(resolve => probe.close(resolve));
const child = spawn(executable, [], {
  windowsHide: true, stdio: 'ignore',
  env: { ...process.env, WEBVIEW2_USER_DATA_FOLDER: profile,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` },
});
let browser, failure;
child.on('error', error => { failure = error; });
try {
  for (let attempt = 0; attempt < 150; attempt++) {
    if (failure) throw failure;
    if (child.exitCode !== null) throw new Error('執行檔提前結束。');
    try { browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`); break; }
    catch { await new Promise(resolve => setTimeout(resolve, 100)); }
  }
  assert.ok(browser);
  const page = browser.contexts()[0].pages().find(page => !page.url().startsWith('devtools:'));
  await page.waitForSelector('.ProseMirror');
  await page.waitForFunction(() => !document.querySelector('#theme').disabled || document.querySelector('#dialog').open);
  if (await page.locator('#dialog').evaluate(dialog => dialog.open)) await page.keyboard.press('Escape');
  assert.ok(!page.url().includes(':5173'));
  assert.ok(!(await page.locator('#save-status').textContent()).includes('有未儲存變更'),'初始範本不應有未儲存提示');
  await page.locator('#side-settings').click();assert.equal(await page.locator('#font-size').inputValue(),'1.25');await page.locator('#source-font-size').fill('1.25');assert.equal(await page.locator('#source-code').evaluate(e=>getComputedStyle(e).fontSize),'20px');await page.locator('#book-info').click();await page.locator('#book-info-dialog').waitFor();await page.getByRole('button',{name:'關閉書籍資料',exact:true}).click();await page.locator('#side-toc').click();assert.ok(await page.locator('#toc-navigation button').count());await page.locator('#side-edit-toc').click();await page.locator('#toc-dialog').waitFor();await page.locator('#toc-cancel').click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));await page.locator('#toggle-right-panel').click();assert.equal(await page.locator('.inspector').isVisible(),false);await page.locator('#toggle-right-panel').click();
  await page.locator('#side-search').click();assert.equal(await page.locator('#sidebar-search').isVisible(),true);await page.locator('#search-query').fill('第一');await page.locator('#search-query').press('Enter');await page.locator('#search-results .search-hit').first().click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));assert.equal(await page.locator('#sidebar-search').isVisible(),true);assert.equal(await page.locator('#layout-controls .panel-toggle svg').count(),2);assert.equal(await page.locator('.indent-toolbar #paragraph-indent').count(),1);
  await page.locator('#side-toc').click();await page.locator('#side-edit-toc').click();await page.locator('#toc-dialog').waitFor();for(const id of ['toc-up','toc-down','toc-left','toc-right','toc-add','toc-delete','toc-modify','rebuild-toc'])assert.equal(await page.locator('#'+id).isVisible(),true);await page.locator('#toc-cancel').click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));
  await page.locator('#side-files').click();await page.locator('#style-files summary').click();await page.locator('#open-css').click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));assert.equal(await page.locator('#source-type').inputValue(),'css');await page.locator('#chapters button').first().click();await page.waitForFunction(()=>!document.body.classList.contains('busy'));assert.equal(await page.locator('#code').getAttribute('aria-pressed'),'true');assert.equal(await page.locator('#source-type').inputValue(),'xhtml');assert.ok((await page.locator('#source-code').textContent()).includes('<html'));assert.ok((await page.locator('#source-code').textContent()).includes('第一章'));
  await setTheme(page,'night');
  await page.locator('#preview').click();
  const preview = page.locator('#preview-frame').contentFrame().locator('body');
  async function expectPreviewColor(color) {
    let observed;
    for(let attempt=0;attempt<100;attempt++){
      try{observed=await preview.evaluate(body=>getComputedStyle(body).backgroundColor);if(observed===color)return;}
      catch(error){observed=String(error);}
      await page.waitForTimeout(50);
    }
    assert.equal(observed,color);
  }
  await expectPreviewColor('rgb(37, 45, 49)');
  await setTheme(page,'book');
  await page.waitForFunction(() => document.documentElement.dataset.theme === 'book');
  await expectPreviewColor('rgb(238, 226, 201)');
  const book = JSON.parse(await readFile('test-results/fixture.frontbook', 'utf8'));
  const result = await page.evaluate(async book => {
    return window.__FRONTBOOK_TEST_API__.invoke('preview_chapter', { book, index: 0 });
  }, book);
  assert.match(result.xhtml, /<ruby>/);
  assert.match(result.xhtml, /epub:type="noteref"/);
  assert.match(result.css, /vertical-rl/);
  assert.equal(await page.locator('#check-format').textContent(),'格式檢查');
  const checked=await page.evaluate(book=>window.__FRONTBOOK_TEST_API__.invoke('check_format',{book}),book);
  assert.deepEqual(checked.issues,[]);assert.ok(checked.files_checked>=6);
  console.log('可攜 release EXE：內嵌介面與 Rust 綜合書 XHTML／Ruby／註腳預覽與格式檢查通過；未修改書籍或復原資料。');
} finally {
  if (browser) await browser.close();
  if (child.exitCode === null) {
    child.kill();
    await new Promise(resolve => child.once('exit', resolve));
  }
}
