export interface DocNode { type:string; attrs?:Record<string,unknown>; content?:DocNode[]; text?:string; marks?:{type:string;attrs?:Record<string,unknown>}[] }
export interface TocEntry {label:string;chapter_id:string;anchor:string|null;children:TocEntry[]}
export interface ImportIssue {path:string;line:number|null;message:string;blocking:boolean}
export interface ImportInfo {source_name:string;version:string;metadata:[string,string][];styles:{path:string;css:string}[];issues:ImportIssue[]}
export interface Chapter { id:string; title:string; include_in_toc:boolean; document:DocNode;linear?:boolean;cover?:boolean }
export interface Asset { id:string;name:string;mime:string;data:string }
export interface EmbeddedFont { family:string;weight:string;style:string;mime:string;data:string }
export interface Book {
  schema_version:number; id:string; metadata:{ title:string;author:string;translator:string;language:string;publisher:string;isbn:string };
  vertical:boolean; styles:{font_size:number;line_height:number;paragraph_spacing:number;paragraph_indent?:number};
  font_family?:string;fonts?:EmbeddedFont[];custom_css?:string;
  chapters:Chapter[];assets:Asset[];cover_id:string|null;toc_mode?:'auto'|'original';toc?:TocEntry[];import_info?:ImportInfo|null;
}
export const newId = () => `id-${crypto.randomUUID()}`;
export const blankDocument = (title:string):DocNode => ({type:'doc',content:[
  {type:'heading',attrs:{id:newId(),level:1,toc:true},content:[{type:'text',text:title}]},
  {type:'paragraph',attrs:{id:newId(),style:'body'}},
]});
export function newBook():Book { return {
  schema_version:2,toc_mode:'auto',toc:[],import_info:null,id:newId(),metadata:{title:'未命名書籍',author:'',translator:'',language:'zh-TW',publisher:'',isbn:''},
  vertical:false,styles:{font_size:20,line_height:1.9,paragraph_spacing:1,paragraph_indent:0},
  chapters:[{id:newId(),title:'第一章',include_in_toc:true,document:blankDocument('第一章')}],assets:[],cover_id:null,
}; }
export class BookHistory {
  past:Book[]=[]; future:Book[]=[]; private lastGroup=''; private lastTime=0;
  constructor(public current:Book) {}
  commit(book:Book,group='') {
    // 同一次 IME 組字包含候選停留與提交，不受一般打字的閒置門檻切割。
    const compositionGroup = /(?:^|:)ime-\d+$/.test(group);
    if (!group || group!==this.lastGroup || (!compositionGroup && Date.now()-this.lastTime>600)) {
      this.past.push(this.current); if(this.past.length>60)this.past.shift();
    }
    this.current=book;this.future=[];this.lastGroup=group;this.lastTime=Date.now();
  }
  boundary(){this.lastGroup='';}
  undo(){const previous=this.past.pop();if(previous){this.future.push(this.current);this.current=previous;this.boundary();}return !!previous;}
  redo(){const next=this.future.pop();if(next){this.past.push(this.current);this.current=next;this.boundary();}return !!next;}
}
export function moveChapter(book:Book,id:string,direction:number):Book {
  const chapters=[...book.chapters];const from=chapters.findIndex(c=>c.id===id);const to=from+direction;
  if(from<0||to<0||to>=chapters.length)return book;
  [chapters[from],chapters[to]]=[chapters[to],chapters[from]];return {...book,chapters};
}
export function removeChapter(book:Book,id:string):Book {
  if(book.chapters.length===1)throw new Error('不能刪除最後一章。');
  if(JSON.stringify(book.toc??[]).includes(id))throw new Error('目錄仍指向此章，請先在「調整目錄」移除對應項目。');
  if(book.chapters.some(c=>c.id!==id&&JSON.stringify(c.document).includes(`chapter:${id}`)))throw new Error('其他章節仍有連結指向此章，請先移除連結。');
  return {...book,chapters:book.chapters.filter(c=>c.id!==id)};
}

export function preservesTargets(book:Book,chapterId:string,document:DocNode):boolean{
 const ids=new Set<string>();const collect=(node:DocNode)=>{if(node.attrs?.id)ids.add(String(node.attrs.id));node.content?.forEach(collect);};collect(document);let valid=true;
 for(const chapter of book.chapters){const scan=(node:DocNode)=>{for(const mark of node.marks??[]){const href=String(mark.attrs?.href??'');const prefix=`chapter:${chapterId}#`;if(href.startsWith(prefix)&&!ids.has(href.slice(prefix.length)))valid=false;}node.content?.forEach(scan);};scan(chapter.id===chapterId?document:chapter.document);}
 if(book.toc?.length){const scan=(items:TocEntry[])=>items.forEach(item=>{if(item.chapter_id===chapterId&&item.anchor&&!ids.has(item.anchor))valid=false;scan(item.children);});scan(book.toc??[]);}return valid;
}
