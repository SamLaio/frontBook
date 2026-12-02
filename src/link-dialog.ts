import type {Book} from './book-state';
import {chapterHeadings} from './toc';

export function chooseLink(book:Book,currentChapterId:string,currentHref=''):Promise<string|undefined>{
  const dialog=document.createElement('dialog');dialog.id='link-dialog';dialog.className='property-dialog';dialog.setAttribute('aria-labelledby','link-dialog-title');
  dialog.innerHTML=`<button type="button" class="dialog-close" aria-label="關閉">×</button><h2 id="link-dialog-title">文字連結</h2>
    <form><label for="link-kind">連結類型</label><select id="link-kind"><option value="internal">書內連結</option><option value="external">網址／電子郵件</option></select>
    <div id="link-internal"><label for="link-chapter">目的章節</label><select id="link-chapter"></select><label for="link-heading">章內位置</label><select id="link-heading"></select></div>
    <div id="link-external" hidden><label for="link-url">網址／電子郵件連結</label><input id="link-url" type="text" placeholder="https://… 或 mailto:…"/></div>
    <p id="link-destination" class="field-help"></p><p id="link-error" role="alert"></p>
    <div class="link-actions"><button type="submit">套用</button><button type="button" id="link-remove">移除連結</button><button type="button" id="link-cancel">取消</button></div></form>`;
  document.body.append(dialog);
  const get=<T extends HTMLElement>(id:string)=>dialog.querySelector<T>('#'+id)!;
  const kind=get<HTMLSelectElement>('link-kind'),chapter=get<HTMLSelectElement>('link-chapter'),heading=get<HTMLSelectElement>('link-heading'),url=get<HTMLInputElement>('link-url');
  const internal=currentHref.startsWith('chapter:');const [targetId,anchor='']=internal?currentHref.slice(8).split('#'):['',''];
  book.chapters.forEach((item,index)=>chapter.add(new Option(`${index+1}. ${item.title}`,item.id)));
  chapter.value=book.chapters.some(c=>c.id===targetId)?targetId:currentChapterId;
  const summary=()=>{get('link-error').textContent='';get('link-destination').textContent=kind.value==='internal'?`前往：${chapter.selectedOptions[0]?.textContent} → ${heading.selectedOptions[0]?.textContent}`:'支援 https://、http:// 與 mailto:。';};
  const headings=()=>{heading.replaceChildren(new Option('章節開頭',''));for(const item of chapterHeadings(book.chapters.find(c=>c.id===chapter.value)!))heading.add(new Option(`${'　'.repeat(item.level-1)}H${item.level}　${item.label||'（無文字標題）'}`,item.id));summary();};
  headings();if(internal&&anchor){if(![...heading.options].some(option=>option.value===anchor))heading.add(new Option('原有書內位置',anchor));heading.value=anchor;}
  kind.value=currentHref&&!internal?'external':'internal';url.value=internal?'':currentHref;
  const mode=()=>{get('link-internal').hidden=kind.value!=='internal';get('link-external').hidden=kind.value!=='external';summary();};mode();kind.onchange=mode;chapter.onchange=headings;heading.onchange=summary;
  return new Promise(resolve=>{
    let result:string|undefined;
    const finish=(value?:string)=>{result=value;dialog.close();};
    dialog.addEventListener('close',()=>{dialog.remove();resolve(result);},{once:true});
    dialog.querySelector<HTMLButtonElement>('.dialog-close')!.onclick=()=>finish();get('link-cancel').onclick=()=>finish();get('link-remove').onclick=()=>finish('');
    dialog.querySelector('form')!.onsubmit=event=>{event.preventDefault();if(kind.value==='internal'){finish(`chapter:${chapter.value}${heading.value?'#'+heading.value:''}`);return;}
      const value=url.value.trim();if(!/^(https?:\/\/|mailto:)\S+$/u.test(value)||/[\u0000-\u001f\u007f]/u.test(value)){get('link-error').textContent='請輸入完整網址或 mailto: 電子郵件連結。';url.focus();return;}finish(value);
    };
    dialog.showModal();(kind.value==='internal'?chapter:url).focus();
  });
}
