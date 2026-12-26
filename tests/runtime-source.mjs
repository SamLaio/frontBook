import {chromium,webkit} from 'playwright';
import assert from 'node:assert/strict';
import {mkdtemp,readFile} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {startRuntime,ready} from './runtime-helpers.mjs';
import {setMetadata} from './ui-helpers.mjs';

for(const engine of [chromium,webkit]){
  const profile=await mkdtemp(join(tmpdir(),'frontbook-source-'));
  const saved=join(profile,'原始碼.frontbook'),epub=join(profile,'原始碼.epub');
  const runtime=await startRuntime({profile,dialogs:[saved,epub,saved]});
  const browser=await engine.launch();
  try{
    const page=await browser.newPage({viewport:{width:1440,height:900}});
    const errors=[];
    page.on('pageerror',e=>errors.push(e.message));
    await page.goto(runtime.url);await ready(page);
    await setMetadata(page,{title:'原始碼測試',author:'測試作者'});
    const click=async id=>{await page.locator('#'+id).click();await ready(page);};
    const source=page.locator('#source-code'),editor=page.locator('.ProseMirror');
    const preview=page.locator('#preview-frame').contentFrame();
    const check=async root=>{
      const p=root.locator('p.intro');
      await p.locator('strong').waitFor({state:'attached'});
      assert.equal(await p.textContent(),'甲  乙丙');
      assert.equal(await p.evaluate(e=>getComputedStyle(e).color),'rgb(14, 82, 96)');
    };
    await click('code');
    const html=(await source.inputValue()).replace('</body>','<p class="intro">甲  <strong>乙</strong>丙</p></body>');
    await source.fill(html);
    await preview.locator('p.intro strong').waitFor();
    await source.fill(html.replace('</strong>',''));
    await page.locator('#revert-source').waitFor();
    await click('save-book');
    assert.equal(await source.getAttribute('aria-invalid'),'true');
    await click('revert-source');
    assert.equal(await source.inputValue(),html);
    await page.selectOption('#source-type','css');await ready(page);
    const css=(await source.inputValue())+'\nbody {font-size: 24px} .intro {color: #0e5260} button {display:none}';
    await source.fill(css);
    await page.waitForFunction(()=>document.querySelector('#preview-frame').srcdoc.includes('#0e5260'));
    await check(preview);
    await source.fill(css+' @import "https://example.invalid/style.css";');
    await page.locator('#revert-source').waitFor();
    await click('revert-source');
    await click('design');await check(editor);
    assert.equal(await editor.evaluate(e=>getComputedStyle(e).fontSize),'24px');
    await click('preview');await check(preview);
    await click('save-book');assert.equal(JSON.parse(await readFile(saved,'utf8')).custom_css,css);
    await click('export-book');assert.equal((await readFile(epub)).readUInt32LE(0),0x04034b50);
    await click('new-book');assert.equal(await editor.locator('.intro').count(),0);
    assert.equal(await editor.evaluate(e=>getComputedStyle(e).fontSize),'20px');
    await click('open-book');await check(editor);
    assert.deepEqual(errors,[]);
    console.log(engine.name(),'原始碼即時套用、錯誤保護、切書、存檔與匯出通過');
  }finally{await runtime.stop();await browser.close();}
}
