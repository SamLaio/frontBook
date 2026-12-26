import {invoke} from './transport';
import type {ImportIssue} from './book-state';
export interface ImportStatus{id:string;state:string;phase:string;source_name:string;roots:string[];issues:ImportIssue[];title:string;author:string;version:string;chapters:number;images:number;toc_items:number;preview:string}
export function reviewImport(id:string):Promise<boolean>{
 const dialog=document.createElement('dialog');dialog.id='import-dialog';dialog.className='property-dialog';dialog.setAttribute('aria-labelledby','import-title');
 dialog.innerHTML=`<h2 id="import-title">開啟 EPUB</h2><p id="import-progress" role="status">正在分析…</p><div id="import-roots" hidden><label for="import-root">此 EPUB 有多個版本，請選擇</label><select id="import-root"></select><button type="button" id="import-analyze">分析此版本</button></div><p id="import-summary"></p><p class="field-help">來源 EPUB 不會被修改。樣式將轉為可編輯格式；儲存時另存 frontBook 專案。</p><ol id="import-issues"></ol><details id="import-preview-box" hidden><summary>預覽封面／第一份文件</summary><iframe id="import-preview" sandbox="" title="EPUB 轉換預覽"></iframe></details><div class="actions"><button type="button" id="import-accept" disabled>匯入</button><button type="button" id="import-cancel">取消</button></div>`;
 document.body.append(dialog);const el=<T extends HTMLElement>(id:string)=>dialog.querySelector<T>('#'+id)!;let finished=false;let timer:ReturnType<typeof setTimeout>|undefined;
 return new Promise(resolve=>{
  const finish=(accept:boolean)=>{if(finished)return;finished=true;clearTimeout(timer);dialog.close();dialog.remove();resolve(accept);};
  el('import-cancel').onclick=()=>finish(false);dialog.oncancel=event=>{event.preventDefault();finish(false);};el('import-accept').onclick=()=>finish(true);
  const refresh=async()=>{try{const status=await invoke<ImportStatus>('import_status',{id});if(finished)return;
   const blockers:HTMLLIElement[]=[];const differences=new Map<string,number>();
   for(const issue of status.issues){
    const detail=`${issue.path}${issue.line?` 第 ${issue.line} 行`:''}：${issue.message}`;
    if(issue.blocking){
     const li=document.createElement('li');li.className='import-error';li.textContent='無法匯入｜'+detail;blockers.push(li);
    }else differences.set(detail,(differences.get(detail)??0)+1);
   }
   el('import-progress').textContent=status.state==='blocked'&&blockers.length?`無法匯入，以下列出 ${blockers.length} 項阻擋原因。`:status.phase;
   el('import-summary').textContent=status.title?`${status.title}｜作者：${status.author||'待補填'}｜EPUB ${status.version}｜${status.chapters} 份文件、${status.images} 張圖片、${status.toc_items} 項原目錄`:status.source_name;
   el('import-issues').replaceChildren(...blockers,...Array.from(differences,([detail,count])=>{
    const li=document.createElement('li');li.textContent='轉換差異｜'+detail+(count>1?`（${count} 次）`:'');return li;
   }));
   el('import-roots').hidden=status.state!=='choose';if(status.state==='choose'){const select=el<HTMLSelectElement>('import-root');select.replaceChildren(...status.roots.map((root,index)=>new Option(root,String(index))));}
   const ready=status.state==='ready'&&!blockers.length;el<HTMLButtonElement>('import-accept').disabled=!ready;el('import-accept').textContent=ready&&status.issues.length?'接受轉換並匯入':'匯入';
   if(ready&&status.preview){const doc=new DOMParser().parseFromString(status.preview,'text/html');doc.querySelectorAll('link,base').forEach(n=>n.remove());const csp=doc.createElement('meta');csp.httpEquiv='Content-Security-Policy';csp.content="default-src 'none'; img-src data:; font-src data:; style-src 'unsafe-inline'";doc.head.prepend(csp);el<HTMLIFrameElement>('import-preview').srcdoc=doc.documentElement.outerHTML;el('import-preview-box').hidden=false;}
   if(['queued','analyzing'].includes(status.state))timer=setTimeout(()=>void refresh(),250);
  }catch(error){if(!finished)el('import-progress').textContent=String(error);}};
  el('import-analyze').onclick=()=>{el('import-roots').hidden=true;void invoke('analyze_import_root',{id,index:Number(el<HTMLSelectElement>('import-root').value)}).then(refresh).catch(e=>{el('import-progress').textContent=String(e);});};
  dialog.showModal();el('import-cancel').focus();void refresh();
 });
}
