import {test} from 'node:test';
import assert from 'node:assert/strict';
import {newBook,blankDocument} from '../src/book-state.ts';
import {searchBook} from '../src/search.ts';
import {schema} from '../src/editor-model.ts';
import {createTable} from '../src/table.ts';
test('全書搜尋跨格式文字、特殊符號與 Unicode，位置可選取',()=>{
  const book=newBook();book.chapters[0].document.content!.push({type:'paragraph',attrs:{id:'p',style:'body'},content:[{type:'text',text:'甲[𠮷'},{type:'text',text:'😀]乙',marks:[{type:'strong'}]}]});
  book.chapters.push({id:'chapter-two',title:'第二章',include_in_toc:true,document:blankDocument('[𠮷😀]')});
  const result=searchBook(book,'[𠮷😀]');assert.equal(result.total,2);
  for(const hit of result.hits){const chapter=book.chapters.find(c=>c.id===hit.chapterId)!;assert.equal(schema.nodeFromJSON(chapter.document).textBetween(hit.from,hit.to),'[𠮷😀]');}
});
test('搜尋包含表格、註腳及結果上限，採不區分大小寫的字面比對',()=>{
  const book=newBook();const table=createTable(1,1,true,1,100).toJSON();table.content[0].content[0].content[0].content=[{type:'text',text:'Test test'}];book.chapters[0].document.content!.push(table,{type:'paragraph',attrs:{id:'notes',style:'body'},content:[{type:'footnote',attrs:{id:'n',text:'TEST'}}]});
  const result=searchBook(book,'test',2);assert.equal(result.total,3);assert.equal(result.hits.length,2);
  assert.equal(searchBook(book,'TEST').hits.at(-1)!.kind,'註腳');assert.equal(searchBook(book,'').total,0);
});

test('長篇搜尋擷取固定長度 Unicode 前後文',()=>{const b=newBook();b.chapters[0].document.content!.push({type:'paragraph',attrs:{id:'long'},content:[{type:'text',text:'𠮷'.repeat(70)+'TARGET'+'😀'.repeat(70)}]});const h=searchBook(b,'target').hits[0];assert.equal(h.before,'𠮷'.repeat(30));assert.equal(h.after,'😀'.repeat(40));});
