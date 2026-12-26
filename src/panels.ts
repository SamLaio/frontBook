import {preferences} from './preferences';
export function initializePanels(){
 const main=document.querySelector<HTMLElement>('main')!,left=document.querySelector<HTMLElement>('.book-panel')!,right=document.querySelector<HTMLElement>('.inspector')!;
 const defaults={left:Math.max(180,Math.min(300,innerWidth*.22)),right:Math.max(200,Math.min(290,innerWidth*.22)),source:50,leftHidden:false,rightHidden:false};const state={...defaults};
 try{const value=JSON.parse(preferences.getItem('frontbook.panels')??'null');if(value){
  if(Number.isFinite(value.source))state.source=value.source;
  for(const side of ['left','right'] as const){if(Number.isFinite(value[side]))state[side]=Math.max(160,Math.min(520,value[side]));state[`${side}Hidden`]=value[`${side}Hidden`]===true;}
 }}catch{}
 const save=()=>{try{preferences.setItem('frontbook.panels',JSON.stringify(state));}catch{}};
 const layout=document.createElement('div');layout.id='layout-controls';layout.setAttribute('aria-label','介面配置');const layoutLabel=document.createElement('span');layoutLabel.textContent='介面配置';layout.append(layoutLabel);document.querySelector('.project-bar')!.append(layout);
 const handles={} as Record<'left'|'right',HTMLDivElement>,toggles={} as Record<'left'|'right',HTMLButtonElement>;
 function render(){for(const side of ['left','right'] as const){main.style.setProperty(`--${side}-width`,`${state[side]}px`);main.classList.toggle(`hide-${side}`,state[`${side}Hidden`]);(side==='left'?left:right).hidden=state[`${side}Hidden`];handles[side].hidden=state[`${side}Hidden`];handles[side].setAttribute('aria-valuenow',String(Math.round(state[side])));toggles[side].setAttribute('aria-pressed',String(!state[`${side}Hidden`]));toggles[side].title=`${state[`${side}Hidden`]?'顯示':'隱藏'}${side==='left'?'左':'右'}側面板`;}}
 function width(side:'left'|'right',value:number){const other=side==='left'?'right':'left';state[side]=Math.max(160,Math.min(value,520,Math.max(160,main.clientWidth-(state[`${other}Hidden`]?0:state[other])-290)));render();}
 function splitter(side:'left'|'right'|'source',label:string,min:number,max:number,resize:(value:number)=>void){
  const handle=document.createElement('div');handle.id=side+'-splitter';handle.className='panel-splitter';handle.tabIndex=0;
  handle.setAttribute('role','separator');handle.setAttribute('aria-orientation','vertical');handle.setAttribute('aria-label',label);
  handle.setAttribute('aria-valuemin',String(min));handle.setAttribute('aria-valuemax',String(max));
  function delta(px:number){
   if(side==='source')return px*100/Math.max(1,handle.parentElement!.clientWidth-handle.offsetWidth);
   return side==='left'?px:-px;
  }
  let drag:{id:number;x:number;value:number}|undefined;
  handle.onpointerdown=e=>{
   if(e.button!==0||!e.isPrimary||drag)return;
   handle.setPointerCapture(e.pointerId);drag={id:e.pointerId,x:e.clientX,value:state[side]};
   document.body.classList.add('resizing-panels');e.preventDefault();
  };
  handle.onpointermove=e=>{if(drag?.id===e.pointerId)resize(drag.value+delta(e.clientX-drag.x));};
  const stop=(e:PointerEvent)=>{
   if(drag?.id!==e.pointerId)return;
   drag=undefined;document.body.classList.remove('resizing-panels');save();
  };
  handle.onpointerup=stop;handle.onpointercancel=stop;handle.onlostpointercapture=stop;
  handle.onkeydown=e=>{
   if(!['ArrowLeft','ArrowRight','Home','End'].includes(e.key))return;
   e.preventDefault();resize(e.key==='Home'?min:e.key==='End'?max:state[side]+delta(e.key==='ArrowRight'?16:-16));save();
  };
  handle.ondblclick=()=>{resize(defaults[side]);save();};
  return handle;
 }
 const source=document.getElementById('source-code')!,split=splitter('source','調整原始碼與預覽寬度',25,75,sourceWidth);
 function sourceWidth(value:number){
  state.source=Math.max(25,Math.min(75,value));
  source.parentElement!.style.setProperty('--source-share',`${state.source}fr`);
  source.parentElement!.style.setProperty('--preview-share',`${100-state.source}fr`);
  split.setAttribute('aria-valuenow',String(Math.round(state.source)));
 }
 source.after(split);sourceWidth(state.source);
 for(const side of ['left','right'] as const){
  const handle=splitter(side,`調整${side==='left'?'左':'右'}側面板寬度`,160,520,value=>width(side,value));handles[side]=handle;
  if(side==='left')left.after(handle);else right.before(handle);
  const toggle=document.createElement('button');toggle.id=`toggle-${side}-panel`;toggle.type='button';toggle.setAttribute('aria-label',side==='left'?'左側面板':'右側面板');toggle.className='panel-toggle';toggle.innerHTML=`<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="3" y="3" width="18" height="18" rx="1"/><path d="${side==='left'?'M9 3v18':'M15 3v18'}"/><rect x="${side==='left'?3:15}" y="3" width="6" height="18" class="panel-side"/></svg>`;toggles[side]=toggle;layout.append(toggle);toggle.onclick=()=>{state[`${side}Hidden`]=!state[`${side}Hidden`];render();save();};
 }
 const settings=document.getElementById('sidebar-settings')!;const properties=document.getElementById('text-properties')!;settings.append(document.querySelector('.theme-picker')!,properties);(properties as HTMLDetailsElement).open=true;
 const metadata=document.getElementById('book-properties')!;const dialog=document.createElement('dialog');dialog.id='book-info-dialog';dialog.className='property-dialog';dialog.setAttribute('aria-labelledby','book-info-title');const title=document.createElement('h2');title.id='book-info-title';title.textContent='書籍資料';const close=document.createElement('button');close.type='button';close.className='dialog-close';close.textContent='×';close.setAttribute('aria-label','關閉書籍資料');close.onclick=()=>dialog.close();dialog.append(close,title,metadata);document.body.append(dialog);document.getElementById('project-title')!.hidden=false;
 function showTab(tab:string){if(state.leftHidden){state.leftHidden=false;render();save();}for(const name of ['files','toc','search','settings']){document.getElementById('sidebar-'+name)!.hidden=name!==tab;const button=document.getElementById('side-'+name)!;button.setAttribute('aria-pressed',String(name===tab));}}
 document.querySelectorAll<HTMLButtonElement>('[data-side-tab]').forEach(b=>b.onclick=()=>showTab(b.dataset.sideTab!));width('left',state.left);width('right',state.right);window.addEventListener('resize',()=>{width('left',state.left);width('right',state.right);save();});for(const name of ['files','toc','search','settings'])document.getElementById('side-'+name)!.setAttribute('aria-pressed',String(name==='files'));return{showTab};
}
