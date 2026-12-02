import { paragraphIndentTransaction } from './paragraph-indent';
import { DOMParser, Fragment, Slice, type Node as PMNode } from 'prosemirror-model';
import { EditorState, NodeSelection, Plugin, TextSelection, Selection } from 'prosemirror-state';
import { EditorView } from 'prosemirror-view';
import { baseKeymap, toggleMark, wrapIn } from 'prosemirror-commands';
import { keymap } from 'prosemirror-keymap';
import { wrapInList } from 'prosemirror-schema-list';
import { schema, rubyTransaction } from './editor-model';
import { newId, type Book, type DocNode } from './book-state';
import { createTable } from './table';

export interface EditorCallbacks {
  allowDocument?:(document:DocNode)=>boolean;book:()=>Book; change:(document:DocNode,group:string,before:object)=>void;
  undo:()=>void;redo:()=>void;boundary:()=>void;
  composition:(active:boolean)=>void;selection:(node:PMNode|null)=>void;message:(text:string)=>void;
}
const idTypes=new Set(['paragraph','heading','blockquote','bullet_list','ordered_list','list_item','image','footnote','table','table_row','table_cell','anchor']);
export function normalizeDocument(doc:DocNode):DocNode {
  const seen=new Set<string>();
  const visit=(node:DocNode):DocNode=>{
    const result={...node,attrs:node.attrs?{...node.attrs}:undefined,content:node.content?.map(visit)};
    if(idTypes.has(node.type)){
      result.attrs??={};let id=result.attrs.id;
      if(typeof id!=='string'||!id||seen.has(id))id=newId();
      result.attrs.id=id;seen.add(id as string);
    }
    return result;
  };
  return visit(doc);
}
export class BookEditor {
  view:EditorView;composing=false;private compositionId=0;
  constructor(element:HTMLElement,document:DocNode,private callbacks:EditorCallbacks){
    this.view=new EditorView(element,{
      state:this.state(document),attributes:{'aria-label':'章節內容',role:'textbox','aria-multiline':'true',spellcheck:'false'},
      dispatchTransaction:tr=>{
        const before=this.view.state.selection.toJSON();
        const result=this.view.state.applyTransaction(tr);if(result.transactions.some(t=>t.docChanged)&&callbacks.allowDocument&&!callbacks.allowDocument(result.state.doc.toJSON())){callbacks.message('此位置仍被目錄或書內連結引用，請先修改引用後再刪除。');this.view.updateState(this.view.state);return;}this.view.updateState(result.state);
        const composition = this.composing || tr.getMeta('composition') !== undefined;
        if(result.transactions.some(t=>t.docChanged))callbacks.change(result.state.doc.toJSON(),composition?`ime-${this.compositionId}`:tr.getMeta('paste')?'': 'typing',before);
        const selection=this.view.state.selection;callbacks.selection(selection instanceof NodeSelection?selection.node:null);
      },
      handleDOMEvents:{
        keydown:(_view,event)=>{
          if((event.ctrlKey||event.metaKey)&&!event.altKey&&!this.composing){
            const undoKey=event.code==='KeyZ'||event.key.toLowerCase()==='z';
            const redoKey=event.code==='KeyY'||event.key.toLowerCase()==='y';
            if(undoKey||redoKey){
              event.preventDefault();if(redoKey||event.shiftKey)callbacks.redo();else callbacks.undo();return true;
            }
          }return false;
        },
        compositionstart:()=>{this.composing=true;this.compositionId++;callbacks.boundary();callbacks.composition(true);return false;},
        // ProseMirror 可能在 compositionend 後才送出最後一筆帶 composition metadata 的交易。
        compositionend:()=>{this.composing=false;callbacks.composition(false);return false;},
        drop:(_view,event)=>{if(event.dataTransfer?.files.length){event.preventDefault();void this.dropImages(event.dataTransfer.files);return true;}return false;},
      },
      handlePaste:(_view,event)=>{
        const html=event.clipboardData?.getData('text/html');const text=event.clipboardData?.getData('text/plain')??'';
        event.preventDefault();callbacks.boundary();
        if(html){
          const source=new window.DOMParser().parseFromString(html,'text/html');
          source.querySelectorAll('script,style,iframe,object,embed,svg,math,link,meta').forEach(node=>node.remove());
          let flattened=false;
          source.querySelectorAll('table').forEach(table=>{
            const rows=[...table.querySelectorAll('tr')];const columns=rows[0]?.querySelectorAll('td,th').length??0;
            if(table.querySelector('table,[colspan],[rowspan]')||rows.length>20||!rows.length||columns>10||!columns||rows.some(row=>row.querySelectorAll('td,th').length!==columns)){
              const paragraph=source.createElement('p');paragraph.textContent=table.textContent;table.replaceWith(paragraph);flattened=true;
            }
          });
          source.querySelectorAll('*').forEach(node=>{
            const href=node.tagName==='A'?node.getAttribute('href'):null;
            for(const attr of [...node.attributes])node.removeAttribute(attr.name);
            if(href&&/^(https?:\/\/|mailto:)/.test(href))node.setAttribute('href',href);
          });
          if(flattened||source.querySelector('img,video,audio'))callbacks.message('已保留支援的文字與簡易表格；合併儲存格、巢狀表格或外部媒體已略去，請檢查結果。');
          const slice=DOMParser.fromSchema(schema).parseSlice(source.body);
          this.view.dispatch(this.view.state.tr.replaceSelection(slice).setMeta('paste',true).scrollIntoView());
        }else{
          const paragraphs=text.split(/\r\n?|\n/).map(line=>schema.nodes.paragraph.create(null,line?schema.text(line):undefined));
          this.view.dispatch(this.view.state.tr.replaceSelection(new Slice(Fragment.fromArray(paragraphs),1,1)).setMeta('paste',true).scrollIntoView());
        }callbacks.boundary();return true;
      },
      handleClickOn:(_view,_pos,node,nodePos,event,direct)=>{
        if(direct&&['ruby','image','footnote','tcy'].includes(node.type.name)){
          this.view.dispatch(this.view.state.tr.setSelection(NodeSelection.create(this.view.state.doc,nodePos)));return true;
        }
        if((event.target as HTMLElement).closest('a'))event.preventDefault();return false;
      },
      nodeViews:{image:(node,_view,getPos)=>{
        const figure=window.document.createElement('figure');figure.className=`w${node.attrs.width}`;
        const img=window.document.createElement('img');const asset=callbacks.book().assets.find(a=>a.id===node.attrs.assetId);
        if(asset)img.src=`data:${asset.mime};base64,${asset.data}`;
        img.alt=node.attrs.alt;figure.append(img);
        figure.addEventListener('contextmenu',event=>{event.preventDefault();if(this.composing)return;const position=getPos();if(typeof position!=='number')return;this.view.dispatch(this.view.state.tr.setSelection(NodeSelection.create(this.view.state.doc,position)));window.dispatchEvent(new CustomEvent('frontbook-image-properties'));});
        if(node.attrs.caption){const caption=window.document.createElement('figcaption');caption.textContent=node.attrs.caption;figure.append(caption);}
        return {dom:figure};
      }},
    });
  }
  private state(document:DocNode){return EditorState.create({doc:schema.nodeFromJSON(normalizeDocument(document)),plugins:[
    keymap({'Mod-b':toggleMark(schema.marks.strong),'Mod-i':toggleMark(schema.marks.em),'Shift-Enter':(state,dispatch)=>{dispatch?.(state.tr.replaceSelectionWith(schema.nodes.hard_break.create()).scrollIntoView());return true;}}),
    keymap(baseKeymap),new Plugin({appendTransaction:(transactions,_old,state)=>{
      if(!transactions.some(t=>t.docChanged))return null;
      let tr=state.tr;const ids=new Set<string>();
      state.doc.descendants((node,pos)=>{if(idTypes.has(node.type.name)){
        let id=node.attrs.id;if(!id||ids.has(id)){id=newId();tr=tr.setNodeMarkup(pos,undefined,{...node.attrs,id});}ids.add(id);
      }});return tr.docChanged?tr:null;
    }}),
  ]});}
  load(document:DocNode,selection?:object){let state=this.state(document);if(selection)state=state.apply(state.tr.setSelection(Selection.fromJSON(state.doc,selection)));this.view.updateState(state);}
  destroy(){this.view.destroy();}
  focus(){this.view.focus();}
  paragraphIndent(indent:number|null){this.callbacks.boundary();this.view.dispatch(paragraphIndentTransaction(this.view.state,indent));this.focus();}
  mark(name:'strong'|'em'|'underline'){this.callbacks.boundary();toggleMark(schema.marks[name])(this.view.state,this.view.dispatch);this.focus();}
  format(value:string){
    this.callbacks.boundary();const state=this.view.state;
    if(value==='blockquote')wrapIn(schema.nodes.blockquote)(state,this.view.dispatch);
    else if(value==='bullet_list'||value==='ordered_list')wrapInList(schema.nodes[value])(state,this.view.dispatch);
    else{let tr=state.tr;state.doc.nodesBetween(state.selection.from,state.selection.to,(node,pos)=>{if(node.isTextblock){const heading=value.startsWith('h');tr=tr.setNodeMarkup(pos,heading?schema.nodes.heading:schema.nodes.paragraph,{...node.attrs,...(heading?{level:Number(value[1]),toc:node.attrs.toc??true}:{style:value})});}});this.view.dispatch(tr);}
    this.focus();
  }
  ruby(annotation:string){
    this.callbacks.boundary();const selection=this.view.state.selection;
    if(selection instanceof NodeSelection&&selection.node.type===schema.nodes.ruby){
      if(!annotation.trim())throw new Error('請填寫註音。');this.updateSelected({annotation:annotation.trim()});
    }else this.view.dispatch(rubyTransaction(this.view.state,annotation));this.focus();
  }
  removeRuby(){const s=this.view.state.selection;if(!(s instanceof NodeSelection)||!['ruby','tcy'].includes(s.node.type.name))throw new Error('請先點選 Ruby 或直排內橫排。');this.callbacks.boundary();this.view.dispatch(this.view.state.tr.replaceWith(s.from,s.to,s.node.content));this.focus();}
  tcy(){const {from,to,$from,$to}=this.view.state.selection;if(from===to||!$from.sameParent($to))throw new Error('請選取同段文字。');let valid=true;this.view.state.doc.nodesBetween(from,to,node=>{if(node.isInline&&!node.isText)valid=false;});if(!valid)throw new Error('請選取純文字。');this.callbacks.boundary();this.view.dispatch(this.view.state.tr.replaceWith(from,to,schema.nodes.tcy.create(null,this.view.state.doc.slice(from,to).content)));}
  note(text:string){if(!text.trim())throw new Error('請填寫註腳內容。');const s=this.view.state.selection;this.callbacks.boundary();if(s instanceof NodeSelection&&s.node.type===schema.nodes.footnote)this.updateSelected({text});else this.view.dispatch(this.view.state.tr.insert(s.to,schema.nodes.footnote.create({id:newId(),text})));this.focus();}
  link(href:string){if(href&&!/^(https?:\/\/|mailto:|chapter:)/.test(href))throw new Error('請使用 http、https、mailto 或章節連結。');const {from,to}=this.view.state.selection;if(from===to)throw new Error('請先選取連結文字。');this.callbacks.boundary();let tr=this.view.state.tr.removeMark(from,to,schema.marks.link);if(href)tr=tr.addMark(from,to,schema.marks.link.create({href}));this.view.dispatch(tr);this.focus();}
  image(assetId:string){this.callbacks.boundary();this.view.dispatch(this.view.state.tr.replaceSelectionWith(schema.nodes.image.create({id:newId(),assetId,alt:'',caption:'',width:100})));this.focus();}
  tableContext(){const selection=this.view.state.selection;if(selection instanceof NodeSelection&&selection.node.type===schema.nodes.table)return {node:selection.node,pos:selection.from};for(let depth=selection.$from.depth;depth>0;depth--)if(selection.$from.node(depth).type===schema.nodes.table)return {node:selection.$from.node(depth),pos:selection.$from.before(depth)};return null;}
  insertTable(rows:number,columns:number,header:boolean,border:number,width:number){this.callbacks.boundary();const table=createTable(rows,columns,header,border,width);this.view.dispatch(this.view.state.tr.replaceSelection(new Slice(Fragment.fromArray([table,schema.nodes.paragraph.create({id:newId(),style:'body'})]),0,0)).scrollIntoView());this.focus();}
  configureTable(header:boolean,border:number,width:number){const selected=this.tableContext();if(!selected)throw new Error('請先將游標放在表格內。');createTable(1,1,header,border,width);this.callbacks.boundary();let tr=this.view.state.tr.setNodeMarkup(selected.pos,undefined,{...selected.node.attrs,border,width});selected.node.forEach((row,offset,rowIndex)=>row.forEach((cell,cellOffset)=>{tr=tr.setNodeMarkup(selected.pos+offset+cellOffset+2,undefined,{...cell.attrs,header:header&&rowIndex===0});}));this.view.dispatch(tr.scrollIntoView());this.focus();}
  updateSelected(attrs:Record<string,unknown>){const s=this.view.state.selection;if(!(s instanceof NodeSelection))throw new Error('請先點選物件。');this.callbacks.boundary();const tr=this.view.state.tr.setNodeMarkup(s.from,undefined,{...s.node.attrs,...attrs});tr.setSelection(NodeSelection.create(tr.doc,s.from));this.view.dispatch(tr);}
  headingToc(included:boolean){const s=this.view.state.selection;const parent=s.$from.parent;if(parent.type!==schema.nodes.heading)throw new Error('請將游標放在標題內。');this.callbacks.boundary();this.view.dispatch(this.view.state.tr.setNodeMarkup(s.$from.before(),undefined,{...parent.attrs,toc:included}));}
  jump(id:string){let target=-1;this.view.state.doc.descendants((node,pos)=>{if(node.attrs.id===id)target=pos;});if(target>=0){this.view.dispatch(this.view.state.tr.setSelection(TextSelection.near(this.view.state.doc.resolve(target+1))).scrollIntoView());this.focus();}}
  jumpRange(from:number,to:number,atom=false){let atomPos=atom?from:-1;if(!atom)this.view.state.doc.nodesBetween(from,to,(node,pos)=>{if(node.isInline&&node.isAtom&&node.content.size&&pos<from&&pos+node.nodeSize>to)atomPos=pos;});const selection=atomPos>=0?NodeSelection.create(this.view.state.doc,atomPos):TextSelection.create(this.view.state.doc,from,to);this.view.dispatch(this.view.state.tr.setSelection(selection).scrollIntoView());this.focus();}
  private async dropImages(files:FileList){window.dispatchEvent(new CustomEvent('frontbook-images',{detail:[...files]}));}
}
