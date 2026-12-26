import {initializePanels} from './panels';
import {headingsToc} from './toc-tree';
import {editToc} from './toc-dialog';
import {reviewImport} from './import-dialog';
import { chooseLink } from './link-dialog';
import { initializeToolbarIcons } from './toolbar-icons';
import { invoke, hasBackend, localService } from './transport';
import {preferences,flushPreferences} from './preferences';
import { NodeSelection } from 'prosemirror-state';
import { BookEditor, normalizeDocument } from './editor-controller';
import { editorFamily } from './editor-model';
import { BookHistory, blankDocument, moveChapter, newBook, newId, removeChapter, preservesTargets, type Asset, type Book, type DocNode } from './book-state';
import './style.css';
import { defaultChapterTitle, unifyChapterNames, renameChapter } from './chapter-names';
import { initializeTheme, themePreview } from './theme';
import { formatSource } from './source-format';
import { connectSourceScroll } from './source-scroll';
import { applyBookCss, previewCss } from './book-css';
import { chapterFilename } from './toc';
import {replaceBook,hitKey} from './search-replace';
import { searchBook } from './search';
import { initializePropertyDialogs } from './property-dialogs';

const el=<T extends HTMLElement>(id:string)=>document.getElementById(id) as T;
initializePropertyDialogs();
const panels=initializePanels();
initializeTheme(el<HTMLSelectElement>('theme'),el<HTMLIFrameElement>('preview-frame'));
// UI em values use a fixed 16 px base; existing book files retain their px model.
const sourceFontInput=el<HTMLInputElement>('source-font-size');
let sourceFontSize=0.8125;
try { const saved=Number(preferences.getItem('frontbook.sourceFontSize'));if(Number.isFinite(saved)&&saved>=0.5&&saved<=2)sourceFontSize=saved; } catch { /* 偏好不可讀時使用預設。 */ }
sourceFontInput.value=String(sourceFontSize);
el('source-code').style.fontSize=`${sourceFontSize*16}px`;
sourceFontInput.addEventListener('input',()=>{
  const value=Number(sourceFontInput.value);if(!Number.isFinite(value)||value<0.5||value>2)return;
  el('source-code').style.fontSize=`${value*16}px`;
  sourceScroll.sync();
  try { preferences.setItem('frontbook.sourceFontSize',String(value)); } catch { /* 不影響書籍或目前畫面。 */ }
});
let history=new BookHistory(newBook());let chapterId=history.current.chapters[0].id;
let revision=0,busy=false;let savedBook:Book|null=history.current;let path:string|null=null;let mode='design';
let selectedSearchHit:string|undefined;
let editor:BookEditor;let recoveryTimer:ReturnType<typeof setTimeout>|undefined;
const sourceCode=el<HTMLTextAreaElement>('source-code');
const sourceType=el<HTMLSelectElement>('source-type');
const autoFormat=el<HTMLInputElement>('auto-format');
const sourceStatus=el('source-status');
let sourceXhtml='',sourceCss='',activeSource='',appliedText='';
let draft=false,sourceVersion=0,sourceTimer:ReturnType<typeof setTimeout>|undefined;
const sourceScroll=connectSourceScroll(sourceCode,el<HTMLIFrameElement>('preview-frame'),
  ()=>mode==='code'&&activeSource==='xhtml'&&!draft?appliedText:'');
let recoveryQueue:Promise<unknown>=Promise.resolve();let recoveryFailed=false;
let recoveryProtected=false;
const book=()=>history.current;
const currentChapter=()=>book().chapters.find(c=>c.id===chapterId)!;
const message=(text:string)=>{el('message').textContent=text;};
const button=(text:string,run:()=>void)=>{const b=document.createElement('button');b.type='button';b.textContent=text;b.addEventListener('click',run);return b;};
const dirty=()=>draft||savedBook===null||(book()!==savedBook&&JSON.stringify(book())!==JSON.stringify(savedBook));
const contexts=new WeakMap<Book,{chapterId:string;selection:object}>();

async function dialog(title:string,body:string,choices:string[],value?:string):Promise<{choice:string;value:string}>{
  const d=el<HTMLDialogElement>('dialog');if(d.open)throw new Error('請先完成目前的對話框。');
  el('dialog-title').textContent=title;el('dialog-body').textContent=body;
  const input=el<HTMLInputElement>('dialog-input');input.value=value??'';input.hidden=value===undefined;el('dialog-label').hidden=input.hidden;
  return new Promise(resolve=>{
    const finish=(choice:string)=>{d.close();resolve({choice,value:input.value});};
    el('dialog-actions').replaceChildren(...choices.map(choice=>button(choice,()=>finish(choice))));
    d.oncancel=event=>{event.preventDefault();finish('取消');};
    d.querySelector('form')!.onsubmit=event=>{event.preventDefault();finish(choices[0]);};
    d.showModal();if(value!==undefined){input.focus();input.select();}else (el('dialog-actions').firstChild as HTMLButtonElement).focus();
  });
}
function setBusy(value:boolean){
  busy=value;document.body.classList.toggle('busy',value);
  document.querySelectorAll<HTMLButtonElement|HTMLInputElement|HTMLSelectElement|HTMLTextAreaElement>('header button,.project-bar input,main button,main input,main select,main textarea').forEach(node=>node.disabled=value||!!editor?.composing);
  editor?.view.setProps({editable:()=>!busy&&mode==='design'});if(!value)renderStatus();
}
async function run(task:()=>Promise<void>|void){if(busy)return;if(editor.composing){message('請先完成或取消輸入法組字。');return;}
const refocus=document.activeElement===sourceCode;
setBusy(true);try{
  if(draft&&!await applySource()){sourceType.value=activeSource;return;}
  const previous=book();
  await task();
  if(mode!=='design'&&previous!==book())await showMode(mode);
}catch(error){const text=error instanceof Error?error.message:String(error);message(text);el('validation-result').textContent=text;el<HTMLDetailsElement>('validation-panel').open=true;
const locations=book().chapters.filter((chapter,index)=>text.includes(chapter.id)||text.includes(chapter.title)||text.includes(`EPUB/text/${chapterFilename(index)}`));
el('validation-locations').replaceChildren(...locations.map(chapter=>button(`前往：${chapter.title}`,()=>void run(()=>switchChapter(chapter.id)))));
if(text.includes('書名與作者')){panels.showTab('settings');openProperties('book-info-dialog');el<HTMLInputElement>(book().metadata.title.trim()?'author':'title').focus();}}finally{setBusy(false);if(draft||(refocus&&mode==='code'&&document.activeElement===document.body))sourceCode.focus();}}
function desktop(){if(!hasBackend())throw new Error('請先執行 frontbook.exe，再使用本機讀寫檔案功能。');}
function bind(id:string,task:()=>Promise<void>|void){const b=el(id);b.addEventListener('mousedown',event=>event.preventDefault());b.addEventListener('click',()=>void run(task));}
function commit(next:Book,group='',before?:object){
  if(next===book())return;
  contexts.set(book(),{chapterId,selection:before??editor.view.state.selection.toJSON()});history.commit(next,group);
  if(!next.chapters.some(c=>c.id===chapterId)){chapterId=next.chapters[0].id;editor.load(next.chapters[0].document);}
  contexts.set(next,{chapterId,selection:editor.view.state.selection.toJSON()});revision++;renderSidebar();renderStatus();queueRecovery();
}
function restore(){
  const context=contexts.get(book());if(context&&book().chapters.some(c=>c.id===context.chapterId))chapterId=context.chapterId;
  if(!book().chapters.some(c=>c.id===chapterId))chapterId=book().chapters[0].id;
  editor.load(currentChapter().document,context?.selection);revision++;renderAll();queueRecovery();
  if(mode==='design')editor.focus();else void run(()=>showMode(mode)).then(()=>{if(mode==='code')sourceCode.focus();});
}
function undo(){if(busy||editor.composing)return;if(draft){revertSource();return;}if(history.undo())restore();}
function redo(){if(busy||editor.composing||draft)return;if(history.redo())restore();}
function renderStatus(){
  el('project-title').textContent=book().metadata.title||'未命名書籍';el('project-title').title=book().metadata.title||'未命名書籍';
  el('save-status').textContent=`${dirty()?'● 有未儲存變更':path?'已儲存':'未編輯'}${path?` · ${path}`:''}${recoveryFailed?' · 自動復原失敗':''}`;
  el('chapter-status').textContent=`${currentChapter().title} · ${editor?.view.state.doc.textContent.length??0} 字`;
  if(!busy&&!editor?.composing){el<HTMLButtonElement>('undo').disabled=!history.past.length;el<HTMLButtonElement>('redo').disabled=!history.future.length;el<HTMLButtonElement>('replace-current').disabled=!selectedSearchHit;el<HTMLButtonElement>('replace-all').disabled=!el<HTMLInputElement>('search-query').value||!el('search-results').children.length;}
}
function visit(node:DocNode,callback:(node:DocNode)=>void){callback(node);node.content?.forEach(child=>visit(child,callback));}
function renderSidebar(){
  el('chapters').replaceChildren(...book().chapters.map((chapter,index)=>{
    const li=document.createElement('li');const b=button(`${index+1}　${chapter.title}`,()=>void run(()=>switchChapter(chapter.id,mode)));
    const filename=document.createElement('small');filename.className='chapter-filename';filename.textContent=chapterFilename(index);b.append(filename);b.title=chapterFilename(index);b.classList.toggle('active',chapter.id===chapterId);b.setAttribute('aria-current',chapter.id===chapterId?'true':'false');
    b.draggable=true;b.addEventListener('dragstart',event=>event.dataTransfer?.setData('text/frontbook-chapter',chapter.id));
    b.addEventListener('dragover',event=>event.preventDefault());b.addEventListener('drop',event=>{event.preventDefault();const id=event.dataTransfer?.getData('text/frontbook-chapter');if(id&&!busy&&!draft&&!editor.composing){const chapters=[...book().chapters];const from=chapters.findIndex(c=>c.id===id);if(from<0)return;const [moved]=chapters.splice(from,1);chapters.splice(index,0,moved);void run(()=>commit({...book(),chapters}));}});
    li.append(b);return li;
  }));
  const navigation:HTMLElement[]=[];const scan=(items:NonNullable<Book['toc']>,depth=0)=>items.forEach(item=>{const control=button(item.label,()=>void run(()=>{if(item.chapter_id){switchChapter(item.chapter_id);if(item.anchor)editor.jump(item.anchor);}}));control.style.paddingInlineStart=`${8+depth*16}px`;control.disabled=!item.chapter_id;control.className='toc-navigation-entry';control.setAttribute('aria-current',String(item.chapter_id===chapterId));navigation.push(control);scan(item.children,depth+1);});scan(book().toc_mode==='original'?book().toc??[]:headingsToc(book()));el('toc-navigation').replaceChildren(...navigation);
  const referenced=new Set<string>();book().chapters.forEach(c=>visit(c.document,node=>{if(node.type==='image')referenced.add(String(node.attrs?.assetId));}));
  el('assets').replaceChildren(...book().assets.map(asset=>{
    const row=document.createElement('div');row.className='asset';const name=button('',()=>void run(()=>previewAsset(asset,name)));name.className='asset-preview';name.title='點選預覽圖片';name.setAttribute('aria-label',`預覽圖片：${asset.name}`);name.textContent=`${asset.name}${book().cover_id===asset.id?'（封面）':''}${!referenced.has(asset.id)&&book().cover_id!==asset.id?' · 未引用':''}`;
    const insert=button('插入',()=>void run(()=>editor.image(asset.id)));insert.className='asset-insert';insert.setAttribute('aria-label',`插入圖片：${asset.name}`);row.append(name,insert);
    if(!referenced.has(asset.id)&&book().cover_id!==asset.id)row.append(button('移除',()=>void run(()=>commit({...book(),assets:book().assets.filter(a=>a.id!==asset.id)}))));return row;
  }));
  if(!el('sidebar-search').hidden)performSearch();
}
async function previewAsset(asset:Asset,previous:HTMLElement):Promise<void>{
  const dialog=document.createElement('dialog');dialog.id='asset-preview-dialog';dialog.className='property-dialog';dialog.setAttribute('aria-labelledby','asset-preview-title');
  const title=document.createElement('h2');title.id='asset-preview-title';title.textContent=asset.name;
  const close=button('×',()=>dialog.close());close.className='dialog-close';close.setAttribute('aria-label','關閉圖片預覽');
  const image=document.createElement('img');image.alt=asset.name;image.src=`data:${asset.mime};base64,${asset.data}`;
  const info=document.createElement('p');info.className='field-help';info.textContent=asset.mime;
  image.onload=()=>{info.textContent=`${image.naturalWidth} × ${image.naturalHeight} px · ${asset.mime}${book().cover_id===asset.id?' · 封面':''}`;};
  image.onerror=()=>{info.textContent='圖片無法顯示。';};
  dialog.append(close,title,image,info);dialog.addEventListener('click',event=>{if(event.target!==image)dialog.close();});document.body.append(dialog);
  await new Promise<void>(resolve=>{dialog.addEventListener('close',()=>{dialog.remove();resolve();queueMicrotask(()=>previous?.focus());},{once:true});dialog.showModal();close.focus();});
}
function textContent(node:DocNode):string{return node.text??node.content?.map(textContent).join('')??'';}
function renderAll(){
  renderSidebar();renderStatus();
  Object.entries(book().metadata).forEach(([key,value])=>{el<HTMLInputElement>(key).value=value;});
  el<HTMLInputElement>('font-size').value=String(book().styles.font_size/16);el<HTMLInputElement>('line-height').value=String(book().styles.line_height);el<HTMLInputElement>('paragraph-spacing').value=String(book().styles.paragraph_spacing);el<HTMLInputElement>('paragraph-indent').value=String(book().styles.paragraph_indent??0);
  applyAppearance();
}
let activeFonts:Book['fonts'];
function applyAppearance(){
  el('editor').classList.toggle('vertical',book().vertical);el('horizontal').setAttribute('aria-pressed',String(!book().vertical));el('vertical').setAttribute('aria-pressed',String(book().vertical));
  const root=editor.view.dom;root.style.fontSize=`${book().styles.font_size}px`;root.style.lineHeight=String(book().styles.line_height);
  const {font_family,fonts}=book();
  if(activeFonts!==fonts){
    el('preview-frame').removeAttribute('srcdoc');
    el('fonts').replaceChildren(...(fonts??[]).map(({family,weight,style,mime})=>{
      const row=document.createElement('li'),details=document.createElement('small');
      const numericWeight=weight==='normal'?'400':weight==='bold'?'700':weight;
      const shape=style==='italic'?'斜體':style==='oblique'?'傾斜體':'直立體';
      details.textContent=`字重 ${numericWeight} · ${shape} · ${mime.replace('font/','').toUpperCase()}`;
      row.append(family,details);return row;
    }));
    activeFonts=fonts;
  }
  root.style.fontFamily=font_family?editorFamily(font_family):'';
  root.style.setProperty('--paragraph-indent',`${book().styles.paragraph_indent??0}em`);
  root.style.setProperty('--paragraph-spacing',`${book().styles.paragraph_spacing}em`);
  applyBookCss(root,book());
  el('custom-css-hint').hidden=book().custom_css==null;
  requestAnimationFrame(()=>{const canvas=document.querySelector<HTMLElement>('.canvas-wrap')!;canvas.scrollLeft=book().vertical?canvas.scrollWidth:0;canvas.scrollTop=0;editor.view.dispatch(editor.view.state.tr.scrollIntoView());});
}
function switchChapter(id:string,view='design'){history.boundary();chapterId=id;editor.load(currentChapter().document);contexts.set(book(),{chapterId,selection:editor.view.state.selection.toJSON()});sourceType.value='xhtml';renderAll();return showMode(view);}
function queueRecovery(){
  if(!hasBackend()||recoveryProtected)return;clearTimeout(recoveryTimer);
  recoveryTimer=setTimeout(()=>{const snapshot=book();recoveryQueue=recoveryQueue.catch(()=>{}).then(()=>invoke('save_recovery',{book:snapshot})).then(()=>{recoveryFailed=false;renderStatus();}).catch(error=>{recoveryFailed=true;renderStatus();message(`自動復原寫入失敗，請立即手動儲存：${String(error)}`);});},700);
}
async function drainRecovery(){clearTimeout(recoveryTimer);await recoveryQueue;}
async function save(saveAs=false):Promise<boolean>{
  desktop();const saved=await invoke<string|null>('save_book',{book:book(),saveAs});if(saved===null)return false;
  path=saved;savedBook=book();await drainRecovery();if(!recoveryProtected)await invoke('clear_recovery');renderStatus();message('專案已儲存；若原檔存在，已保留前一份 .bak。');return true;
}
async function canLeave():Promise<boolean>{
  if(!dirty())return true;
  const result=await dialog('尚有未儲存變更','離開前要儲存這本書嗎？',['儲存','放棄','取消']);
  if(result.choice==='儲存')return save();return result.choice==='放棄';
}
async function loadBook(value:Book,source:string|null,saved:boolean){
  const unified=value.import_info?value:unifyChapterNames(value);if(unified!==value)value=unified;await drainRecovery();history=new BookHistory(value);chapterId=value.chapters[0].id;path=source;revision=0;savedBook=saved?value:null;
  sourceType.value='xhtml';editor.load(currentChapter().document);renderAll();await showMode('design');
}
interface ChapterPreview {xhtml:string;css:string}
function renderPreview({xhtml,css}:ChapterPreview,split=mode==='code'){
  sourceXhtml=xhtml;sourceCss=css;
  const doc=new DOMParser().parseFromString(xhtml,'text/html');doc.querySelector('link')?.remove();
  doc.querySelectorAll('a').forEach(a=>{if(!a.getAttribute('href')?.startsWith('#')){a.removeAttribute('href');a.title='閱讀預覽中請由左側切換章節；匯出的 EPUB 保留完整連結。';}});
  const style=doc.createElement('style');style.textContent=previewCss(css,book());doc.head.append(style);
  const csp=doc.createElement('meta');csp.httpEquiv='Content-Security-Policy';csp.content="default-src 'none'; img-src data:; font-src data:; style-src 'unsafe-inline'";doc.head.prepend(csp);
  doc.querySelectorAll('img').forEach(img=>{const asset=book().assets.find(a=>img.getAttribute('src')?.endsWith(`${a.id}.${a.mime==='image/png'?'png':'jpg'}`));if(asset)img.src=`data:${asset.mime};base64,${asset.data}`;});
  if(split)sourceScroll.prepare(doc);
  const frame=el<HTMLIFrameElement>('preview-frame');frame.srcdoc=doc.documentElement.outerHTML;themePreview(frame);frame.style.width=el<HTMLSelectElement>('preview-width').value;
}
async function showMode(value:string){
  if(value!=='design'){
    desktop();
    const index=book().chapters.findIndex(c=>c.id===chapterId);
    renderPreview(await invoke<ChapterPreview>('preview_chapter',{book:book(),index}),value==='code');
    if(value==='code')await displaySource(autoFormat.checked);
  }
  mode=value;
  el('source-tools').hidden=sourceCode.hidden=mode!=='code';
  el('editor').hidden=mode!=='design';el('preview-frame').hidden=mode==='design';
  sourceCode.parentElement!.classList.toggle('source-split',mode==='code');
  for(const group of formatToolbar.querySelectorAll('fieldset'))group.disabled=mode==='code'&&!group.contains(el('undo'));
  ['design','preview','code'].forEach(id=>el(id).setAttribute('aria-pressed',String(id===mode)));
  editor.view.setProps({editable:()=>!busy&&mode==='design'});
}
function sourceHint(){
  sourceStatus.classList.remove('error');
  sourceCode.removeAttribute('aria-invalid');
  sourceStatus.textContent=activeSource==='original-css'?'唯讀 · 匯入時的原始樣式':activeSource==='css'?'即時套用 · 自訂 CSS 優先於全書設定':'即時套用 · 編輯 <body> 內的章節內容';
  el('reset-css').hidden=activeSource!=='css'||book().custom_css==null;
  el('revert-source').hidden=true;
}
async function displaySource(formatted:boolean){
  activeSource=sourceType.value;
  const original=activeSource==='original-css';
  const type=activeSource==='xhtml'?'xhtml':'css';
  const source=original?(book().import_info?.styles??[]).map(style=>`/* 來源參考：${style.path.replace(/\*\//g,'* /')} */\n${style.css}`).join('\n\n'):type==='css'?sourceCss:sourceXhtml;
  sourceCode.readOnly=original;
  sourceHint();
  let value=source;
  if(formatted)try{value=await formatSource(source,type);}catch{sourceStatus.textContent='無法自動排版，已顯示原始內容。';}
  sourceCode.value=value;
  appliedText=sourceCode.value;
  sourceCode.setSelectionRange(0,0);
  sourceCode.scrollTop=sourceCode.scrollLeft=0;
  sourceScroll.sync();
}
function revertSource(){
  clearTimeout(sourceTimer);sourceVersion++;
  draft=false;sourceCode.value=appliedText;sourceHint();renderStatus();sourceCode.focus();
  sourceScroll.sync();
}
async function applySource(){
  clearTimeout(sourceTimer);
  const version=++sourceVersion;
  const text=sourceCode.value;
  const index=book().chapters.findIndex(c=>c.id===chapterId);
  try{
    let result:ChapterPreview;
    if(activeSource==='css'){
      await invoke('validate_css',{css:text});
      if(version!==sourceVersion)return false;
      result={xhtml:sourceXhtml,css:text};
      commit({...book(),custom_css:text},'source-css');
      applyBookCss(editor.view.dom,book());
      el('custom-css-hint').hidden=false;
    }else{
      const document=await invoke<DocNode>('parse_chapter',{book:book(),index,source:text});
      if(version!==sourceVersion)return false;
      if(!preservesTargets(book(),chapterId,document))throw new Error('請保留連結及目錄使用的錨點。');
      const chapters=book().chapters.map((c,i)=>i===index?{...c,document}:c);
      result=await invoke<ChapterPreview>('preview_chapter',{book:{...book(),chapters},index});
      if(version!==sourceVersion)return false;
      const before=editor.view.state.selection.toJSON();
      editor.load(document);
      commit({...book(),chapters},`source-${chapterId}`,before);
    }
    renderPreview(result);
    draft=false;appliedText=text;sourceHint();renderStatus();
    return true;
  }catch(error){
    if(version===sourceVersion){
      sourceStatus.textContent=`尚未套用，請修正或捨棄修改。 ${String(error)}`;
      sourceStatus.classList.add('error');sourceCode.setAttribute('aria-invalid','true');
      el('revert-source').hidden=false;
    }
    return false;
  }
}
sourceCode.addEventListener('input',event=>{
  if(sourceCode.readOnly||mode!=='code')return;
  clearTimeout(sourceTimer);sourceVersion++;
  draft=sourceCode.value!==appliedText;renderStatus();sourceHint();
  if(!draft){sourceScroll.sync();return;}
  sourceStatus.textContent='等待套用…';
  if(!(event as InputEvent).isComposing)sourceTimer=setTimeout(()=>void applySource(),180);
});
sourceCode.addEventListener('compositionend',()=>{
  if(draft){clearTimeout(sourceTimer);sourceTimer=setTimeout(()=>void applySource(),180);}
});
sourceCode.addEventListener('keydown',event=>{
  if(draft||event.isComposing||!(event.metaKey||event.ctrlKey))return;
  const key=event.key.toLowerCase();
  if(key==='z'||key==='y'){event.preventDefault();if(key==='y'||event.shiftKey)redo();else undo();}
});
el('revert-source').addEventListener('click',revertSource);
bind('reset-css',()=>{
  const next={...book()};delete next.custom_css;
  commit(next);applyAppearance();
});

sourceType.add(new Option('來源 CSS（僅供參考）','original-css'));
const documentTabs=document.createElement('nav');documentTabs.className='document-tabs';documentTabs.setAttribute('aria-label','文件檢視');
const zoomControl=el('zoom').closest('label')!;zoomControl.classList.add('zoom-control');documentTabs.append(zoomControl);
const widthControl=el('preview-width').closest('label')!;widthControl.classList.add('zoom-control');documentTabs.append(widthControl);
for(const id of ['design','code','preview'])documentTabs.append(el(id));
document.querySelector('[aria-label="視圖與排版"] .divider')?.remove();
el('editor').closest('.canvas-wrap')!.after(documentTabs);
const formatToolbar=document.querySelector<HTMLElement>('[aria-label="編輯工具"]')!;
for(const [id,label] of [['underline','底線'],['bullets','項目清單'],['numbering','編號清單'],['image-settings','圖片設定'],['insert-table','插入表格'],['table-settings','表格設定']]){
  const control=document.createElement('button');control.id=id;control.type='button';control.textContent=label;control.title=label;formatToolbar.append(control);
}
const toolbarGroups=[['編輯',['undo','redo']],['文字格式',['format','bold','italic','underline','bullets','numbering','link','tcy','horizontal','vertical']],['圖片',['insert-image','image-settings']],['表格',['insert-table','table-settings']]] as const;
const groups=toolbarGroups.map(([label,ids])=>{const group=document.createElement('fieldset');group.className='toolbar-group';const legend=document.createElement('legend');legend.textContent=label;group.append(legend,...ids.map(id=>el(id)));return group;});
formatToolbar.replaceChildren(...groups);
const indentGroup=document.createElement('fieldset');indentGroup.className='toolbar-group indent-toolbar';const indentLegend=document.createElement('legend');indentLegend.textContent='首行縮排';const indentLabel=el<HTMLLabelElement>('paragraph-indent').previousElementSibling!;const indentInput=el<HTMLInputElement>('paragraph-indent');indentLabel.textContent='字';const indentHint=indentInput.nextElementSibling;indentHint?.remove();indentInput.setAttribute('aria-label','首行縮排字數');indentInput.title='首行縮排（0–4 字）';const whole=document.createElement('button');whole.type='button';whole.textContent='套用全書縮排';whole.id='apply-book-indent';indentGroup.append(indentLegend,indentInput,indentLabel,el('apply-paragraph-indent'),el('reset-paragraph-indent'),whole);formatToolbar.append(indentGroup);
initializeToolbarIcons();
document.querySelector('[aria-label="視圖與排版"]')?.remove();

editor=new BookEditor(el('editor'),currentChapter().document,{
  book,allowDocument:document=>preservesTargets(book(),chapterId,document),change:(document,group,before)=>commit({...book(),chapters:book().chapters.map(c=>c.id===chapterId?{...c,document}:c)},group?`${chapterId}:${group}`:'',before),
  undo,redo,boundary:()=>history.boundary(),message,
  composition:active=>{el('composition-status').textContent=active?'輸入法組字中':'可編輯';setBusy(busy);},
  selection:node=>{
    if(node?.type.name==='ruby')el<HTMLInputElement>('annotation').value=node.attrs.annotation;
    if(node?.type.name==='footnote')el<HTMLTextAreaElement>('note-text').value=node.attrs.text;
    if(node?.type.name==='image'){
      el<HTMLInputElement>('image-alt').value=node.attrs.alt;el<HTMLInputElement>('image-caption').value=node.attrs.caption;el<HTMLSelectElement>('image-width').value=String(node.attrs.width);el('image-hint').textContent='更新選取圖片的屬性。';
    }
  },
});
// 初始化即讓 Rust 與 ProseMirror 接受同一份具穩定識別碼的結構。
history.current={...book(),chapters:book().chapters.map(c=>({...c,document:normalizeDocument(c.document)}))};savedBook=book();
renderAll();

for(const key of Object.keys(book().metadata) as (keyof Book['metadata'])[]){
  el<HTMLInputElement>(key).addEventListener('input',()=>{commit({...book(),metadata:{...book().metadata,[key]:el<HTMLInputElement>(key).value}},`metadata-${key}`);});
}
for(const [id,operation]of [['undo',undo],['redo',redo]] as const){el(id).addEventListener('mousedown',e=>e.preventDefault());el(id).addEventListener('click',operation);}
bind('new-book',async()=>{if(!await canLeave())return;desktop();await drainRecovery();if(!recoveryProtected)await invoke('clear_recovery');await loadBook(await invoke<Book>('new_book'),null,true);message('已建立新書。');});
async function acceptImport(id:string){
 let committed=false;let previous:{history:BookHistory;chapterId:string;path:string|null;revision:number;savedBook:Book|null;selection:object}|undefined;
 try{if(!await reviewImport(id))return;if(recoveryProtected)throw new Error('請先處理尚未決定的復原資料，再匯入 EPUB。');if(!await canLeave())return;await drainRecovery();previous={history,chapterId,path,revision,savedBook,selection:editor.view.state.selection.toJSON()};
 const candidate=await invoke<Book>('commit_epub_import',{id});committed=true;await loadBook(candidate,null,true);await invoke('finish_epub_import',{id,accept:true});committed=false;message('EPUB 已匯入。請另存 .frontbook 專案；原 EPUB 未修改。');
 }catch(error){if(committed&&previous){await invoke('finish_epub_import',{id,accept:false});committed=false;history=previous.history;chapterId=previous.chapterId;path=previous.path;revision=previous.revision;savedBook=previous.savedBook;editor.load(currentChapter().document,previous.selection);renderAll();}throw error;}finally{if(!committed)await invoke('cancel_import',{id});}
}
async function openBook(externalPath?:string){desktop();await drainRecovery();const result=await invoke<{book:Book|null;path:string|null;import_id?:string;project_id?:string}>('open_book',{path:externalPath??null});if(!result)return;if(result.import_id)await acceptImport(result.import_id);else if(result.book&&result.project_id){const accept=await canLeave();await invoke('activate_opened_project',{id:result.project_id,accept});if(!accept)return;if(!recoveryProtected)await invoke('clear_recovery');await loadBook(result.book,result.path,true);message('已開啟專案。');}}
bind('open-book',()=>openBook());
bind('save-book',()=>save().then(()=>{}));bind('save-as',()=>save(true).then(()=>{}));
bind('check-format',async()=>{desktop();message('正在執行格式檢查…');const result=await invoke<{files_checked:number;issues:{path:string;line:number|null;message:string}[]}>('check_format',{book:book()});el('validation-result').textContent=result.issues.length?`格式檢查發現 ${result.issues.length} 項錯誤：\n`+result.issues.map(issue=>`${issue.path}${issue.line?` 第 ${issue.line} 行`:''}：${issue.message}`).join('\n'):`格式檢查通過：已檢查 ${result.files_checked} 個檔案。`;el<HTMLDetailsElement>('validation-panel').open=true;const locations=book().chapters.filter((_,index)=>result.issues.some(issue=>issue.path===`EPUB/text/${chapterFilename(index)}`));el('validation-locations').replaceChildren(...locations.map(chapter=>button(`前往：${chapter.title}`,()=>void run(()=>switchChapter(chapter.id)))));message(result.issues.length?'格式檢查發現錯誤，請查看下方結果。':'格式檢查通過。');});
bind('export-book',async()=>{desktop();message('正在執行格式檢查並匯出 EPUB…');const result=await invoke<{path:string|null;report:string}>('export_book',{book:book()});el('validation-result').textContent=result.report;el('validation-locations').replaceChildren();el<HTMLDetailsElement>('validation-panel').open=true;message(result.path?`已匯出 EPUB：${result.path}`:'已取消匯出，書籍未變更。');});
bind('add-chapter',async()=>{const result=await dialog('新增章節','輸入章節名稱。',['新增','取消'],defaultChapterTitle(book().chapters.length+1));if(result.choice!=='新增')return;const title=result.value.trim();if(!title)throw new Error('章節名稱不可為空。');const chapter={id:newId(),title,include_in_toc:true,document:blankDocument(title)};commit({...book(),chapters:[...book().chapters,chapter]});switchChapter(chapter.id);});
bind('rename-chapter',async()=>{const result=await dialog('章節改名','同步同名章首標題，並保留章節連結。',['更新','取消'],currentChapter().title);if(result.choice==='更新'){if(!result.value.trim())throw new Error('章節名稱不可為空。');commit(renameChapter(book(),chapterId,result.value.trim()));editor.load(currentChapter().document);}});
bind('delete-chapter',async()=>{const next=removeChapter(book(),chapterId);if((await dialog('刪除章節',`刪除「${currentChapter().title}」？可用復原還原。`,['刪除','取消'])).choice==='刪除'){commit(next);if(!next.chapters.some(c=>c.id===chapterId))switchChapter(next.chapters[0].id);}});
bind('chapter-up',()=>commit(moveChapter(book(),chapterId,-1)));bind('chapter-down',()=>commit(moveChapter(book(),chapterId,1)));
bind('bold',()=>editor.mark('strong'));bind('italic',()=>editor.mark('em'));
bind('underline',()=>editor.mark('underline'));
bind('bullets',()=>editor.format('bullet_list'));bind('numbering',()=>editor.format('ordered_list'));
function openProperties(id:string){const panel=el(id);if(panel instanceof HTMLDialogElement){if(!panel.open)panel.showModal();}else{(panel as HTMLDetailsElement).open=true;panel.scrollIntoView({block:'nearest'});}}
bind('book-info',()=>openProperties('book-info-dialog'));
bind('side-search',openSearch);

bind('image-settings',()=>{const selected=editor.view.state.selection;if(!(selected instanceof NodeSelection)||selected.node.type.name!=='image')throw new Error('請先點選圖片，或在圖片上按右鍵。');openProperties('image-properties');});
window.addEventListener('frontbook-image-properties',()=>void run(()=>openProperties('image-properties')));
bind('insert-table',()=>{openProperties('table-properties');el('table-hint').textContent='設定列數與欄數後，按「插入新表格」。';});
bind('table-settings',()=>{openProperties('table-properties');const selected=editor.tableContext();if(selected){el<HTMLInputElement>('table-rows').value=String(selected.node.childCount);el<HTMLInputElement>('table-columns').value=String(selected.node.firstChild!.childCount);el<HTMLSelectElement>('table-border').value=String(selected.node.attrs.border);el<HTMLSelectElement>('table-width').value=String(selected.node.attrs.width);el<HTMLInputElement>('table-header').checked=selected.node.firstChild!.firstChild!.attrs.header;el('table-hint').textContent='更新框線、寬度與表頭；儲存格內容保留。';}else el('table-hint').textContent='請先將游標放在表格的儲存格內，再按「表格設定」。';});
bind('create-table',()=>{editor.insertTable(Number(el<HTMLInputElement>('table-rows').value),Number(el<HTMLInputElement>('table-columns').value),el<HTMLInputElement>('table-header').checked,Number(el<HTMLSelectElement>('table-border').value),Number(el<HTMLSelectElement>('table-width').value));el<HTMLDialogElement>('table-properties').close();});
bind('apply-table',()=>{editor.configureTable(el<HTMLInputElement>('table-header').checked,Number(el<HTMLSelectElement>('table-border').value),Number(el<HTMLSelectElement>('table-width').value));el<HTMLDialogElement>('table-properties').close();});
el<HTMLSelectElement>('format').addEventListener('change',()=>{if(!busy&&!editor.composing){try{editor.format(el<HTMLSelectElement>('format').value);}catch(error){message(String(error));}}});
bind('horizontal',()=>{commit({...book(),vertical:false});applyAppearance();editor.focus();});bind('vertical',()=>{commit({...book(),vertical:true});applyAppearance();editor.focus();});
bind('add-ruby',()=>editor.ruby(el<HTMLInputElement>('annotation').value));bind('remove-ruby',()=>editor.removeRuby());bind('tcy',()=>editor.tcy());bind('add-note',()=>editor.note(el<HTMLTextAreaElement>('note-text').value));
bind('link',async()=>{const selection=editor.view.state.selection;if(selection.empty)throw new Error('請先選取要加上或修改連結的文字。');let href='';editor.view.state.doc.nodesBetween(selection.from,selection.to,node=>{const mark=node.marks.find(mark=>mark.type.name==='link');if(mark&&!href)href=String(mark.attrs.href);});const result=await chooseLink(book(),chapterId,href);if(result!==undefined)editor.link(result);});
bind('insert-image',async()=>{desktop();const asset=await invoke<Asset|null>('import_image');if(asset){commit({...book(),assets:[...book().assets,asset]});editor.image(asset.id);}});
bind('apply-image',()=>{const s=editor.view.state.selection;if(!(s instanceof NodeSelection)||s.node.type.name!=='image')throw new Error('請先點選圖片。');editor.updateSelected({alt:el<HTMLInputElement>('image-alt').value,caption:el<HTMLInputElement>('image-caption').value,width:Number(el<HTMLSelectElement>('image-width').value)});el<HTMLDialogElement>('image-properties').close();});
bind('set-cover',()=>{const s=editor.view.state.selection;if(!(s instanceof NodeSelection)||s.node.type.name!=='image')throw new Error('請先點選圖片。');commit({...book(),cover_id:s.node.attrs.assetId});});
bind('clear-cover',()=>commit({...book(),cover_id:null}));
bind('apply-paragraph-indent',()=>editor.paragraphIndent(Number(el<HTMLInputElement>('paragraph-indent').value)));
bind('reset-paragraph-indent',()=>editor.paragraphIndent(null));
bind('apply-book-indent',()=>{const indent=Number(el<HTMLInputElement>('paragraph-indent').value);if(!Number.isFinite(indent)||indent<0||indent>4)throw new Error('首行縮排需為 0–4 字。');commit({...book(),styles:{...book().styles,paragraph_indent:indent}});applyAppearance();});
bind('apply-style',()=>{const styles={font_size:Number(el<HTMLInputElement>('font-size').value)*16,line_height:Number(el<HTMLInputElement>('line-height').value),paragraph_spacing:Number(el<HTMLInputElement>('paragraph-spacing').value),paragraph_indent:book().styles.paragraph_indent??0};if(!Object.values(styles).every(Number.isFinite)||styles.paragraph_indent<0||styles.paragraph_indent>4||styles.font_size<10||styles.font_size>48||styles.line_height<1||styles.line_height>3||styles.paragraph_spacing<0||styles.paragraph_spacing>4)throw new Error('請輸入範圍內的全書樣式數值。');commit({...book(),styles});applyAppearance();});
for(const id of ['design','preview','code'])bind(id,()=>showMode(id));
bind('format-source',()=>displaySource(true));
function performSearch(){
  const query=el<HTMLInputElement>('search-query').value;const result=searchBook(book(),query);
  el('search-status').textContent=!query?'輸入文字開始搜尋。':result.total?`共 ${result.total} 筆${result.total>result.hits.length?'，顯示前 500 筆，請縮小搜尋範圍':''}`:'沒有符合的文字。';
  if(!result.hits.some(h=>hitKey(h)===selectedSearchHit))selectedSearchHit=result.hits[0]?hitKey(result.hits[0]):undefined;
  const rows=result.hits.map(hit=>{const row=document.createElement('li');const control=button('',()=>void run(async()=>{selectedSearchHit=hitKey(hit);switchChapter(hit.chapterId);await showMode('design');}).then(()=>{if(chapterId===hit.chapterId&&!busy)editor.jumpRange(hit.from,hit.to,hit.atom);}));control.className='search-hit';control.setAttribute('aria-pressed',String(hitKey(hit)===selectedSearchHit));const title=document.createElement('strong');title.textContent=`${hit.chapterTitle} · ${hit.kind}`;const snippet=document.createElement('span');const mark=document.createElement('mark');mark.textContent=hit.match;snippet.append(document.createTextNode(hit.before),mark,document.createTextNode(hit.after));control.append(title,snippet);row.append(control);return row;});
  el('search-results').replaceChildren(...rows);el<HTMLButtonElement>('replace-current').disabled=!selectedSearchHit||busy;el<HTMLButtonElement>('replace-all').disabled=!result.total||busy;
}
function openSearch(){panels.showTab('search');performSearch();requestAnimationFrame(()=>el<HTMLInputElement>('search-query').focus());}
async function replaceSearch(all:boolean){performSearch();if(!all&&!selectedSearchHit)return;const query=el<HTMLInputElement>('search-query').value;if(!query)return;const result=replaceBook(book(),query,el<HTMLInputElement>('replace-text').value,all?undefined:selectedSearchHit);if(result.count){commit(result.book);editor.load(currentChapter().document);contexts.set(book(),{chapterId,selection:editor.view.state.selection.toJSON()});applyAppearance();if(mode!=='design')await showMode(mode);}performSearch();el('replace-status').textContent=`已取代 ${result.count} 筆${result.count?'，可用復原還原。':'。'}`;}
bind('replace-current',()=>replaceSearch(false));bind('replace-all',()=>replaceSearch(true));

el('sidebar-search').addEventListener('keydown',event=>{if(event.key==='Escape'){event.preventDefault();panels.showTab('files');editor.focus();}});
el('search-form').addEventListener('submit',event=>{event.preventDefault();performSearch();});
let searchTimer:ReturnType<typeof setTimeout>;
el('search-query').addEventListener('input',()=>{clearTimeout(searchTimer);searchTimer=setTimeout(performSearch,200);});
async function editBookToc(){const result=await editToc(book());if(result?.book){const selection=editor.view.state.selection.toJSON();commit(result.book);editor.load(currentChapter().document,selection);message('目錄已更新，可用復原還原。');}else if(result?.jump){switchChapter(result.jump.chapter);if(result.jump.anchor)editor.jump(result.jump.anchor);}}
bind('side-edit-toc',editBookToc);
bind('open-css',()=>{sourceType.value='css';return showMode('code');});
sourceType.addEventListener('change',()=>void run(()=>displaySource(autoFormat.checked)));
autoFormat.addEventListener('change',()=>void run(()=>displaySource(autoFormat.checked)));
el('preview-width').addEventListener('change',()=>el<HTMLIFrameElement>('preview-frame').style.width=el<HTMLSelectElement>('preview-width').value);
el('zoom').addEventListener('change',()=>{el('editor').style.zoom=el<HTMLSelectElement>('zoom').value;});
window.addEventListener('frontbook-images',event=>void run(async()=>{
  const files=(event as CustomEvent<File[]>).detail;
  for(const file of files){if(file.size>20_000_000||!['image/png','image/jpeg'].includes(file.type))throw new Error('僅支援 20 MB 以內的 PNG／JPEG。');
    const data=await new Promise<string>((resolve,reject)=>{const reader=new FileReader();reader.onload=()=>resolve(String(reader.result).split(',')[1]);reader.onerror=()=>reject(new Error('圖片讀取失敗。'));reader.readAsDataURL(file);});
    const asset={id:newId(),name:file.name,mime:file.type,data};commit({...book(),assets:[...book().assets,asset]});editor.image(asset.id);
  }
}));
window.addEventListener('keydown',event=>{if((event.ctrlKey||event.metaKey)&&event.key.toLowerCase()==='f'){event.preventDefault();if(!busy&&!editor.composing)openSearch();}else if((event.ctrlKey||event.metaKey)&&event.key.toLowerCase()==='s'){event.preventDefault();void run(()=>save(event.shiftKey).then(()=>{}));}});
let closing=false;
window.addEventListener('beforeunload',event=>{if(!closing&&dirty())event.preventDefault();});
bind('quit-app',async()=>{desktop();if(!await canLeave())return;await drainRecovery();await flushPreferences();if(!recoveryProtected)await invoke('clear_recovery');await invoke('shutdown');closing=true;document.querySelectorAll<HTMLElement>('header,main,.project-bar').forEach(node=>node.hidden=true);document.body.append(Object.assign(document.createElement('p'),{textContent:'frontBook 已結束，可以關閉此分頁。'}));});
window.addEventListener('frontbook-disconnected',()=>{if(!closing){setBusy(true);message('本機程式已停止或連線中斷。請重新執行 frontbook.exe；目前畫面內容仍保留。');}});
window.addEventListener('frontbook-preference-error',()=>message('介面偏好無法儲存，書籍內容未受影響。'));
el('quit-app').hidden=!localService;
if(hasBackend()){

  void run(async()=>{
    let resume=true;
    const recovery=await invoke<Book|null>('get_recovery');
    if(recovery){
      recoveryProtected=true;
      const result=await dialog('找到自動復原資料',`要復原「${recovery.metadata.title}」嗎？原始專案不會被覆寫，復原後請另存。`,['復原','捨棄']);
      if(result.choice==='復原'){await invoke('prepare_recovery');resume=false;recoveryProtected=false;await loadBook(recovery,null,false);message('已復原，請儲存到新檔案。');}
      else if(result.choice==='捨棄'){await invoke('clear_recovery');recoveryProtected=false;}
      else {resume=false;message('復原資料已保留；在處理前不寫入新的自動復原。');}
    }
    const startup=await invoke<string|null>('take_startup_file');
    if(startup)await openBook(startup);
    else if(resume){const previous=await invoke<{book:Book;path:string}|null>('resume_session');if(previous){await loadBook(previous.book,previous.path,true);message('已重新連線至目前專案。');}}
  });
}else message('介面測試模式；請執行 frontbook.exe 以啟用本機儲存、開啟與匯出。');
if(import.meta.env.DEV)Object.defineProperty(window,'__frontbook',{value:{snapshot:()=>({book:book(),document:editor.view.state.doc.toJSON(),revision,composing:editor.composing,selection:{from:editor.view.state.selection.from,to:editor.view.state.selection.to}})}});
