import { test } from 'node:test';
import assert from 'node:assert/strict';
import { newBook } from '../src/book-state.ts';
import { chapterToc, chapterFilename } from '../src/toc.ts';
import { renameChapter } from '../src/chapter-names.ts';

test('目錄直接採 H1–H3，不額外產生章名項目',()=>{
  const chapter=newBook().chapters[0];
  chapter.document.content!.push({type:'heading',attrs:{id:'section',level:2,toc:true},content:[{type:'text',text:'山中小節'}]});
  assert.deepEqual(chapterToc(chapter).map(h=>h.label),['第一章','山中小節']);
  chapter.title='山海旅途';assert.deepEqual(chapterToc(chapter).map(h=>h.label),['第一章','山中小節']);
  assert.equal(chapterFilename(0),'chapter-001.xhtml');assert.equal(chapterFilename(999),'chapter-1000.xhtml');
});
test('章節改名同步同名章首，穩定 ID 保留',()=>{
  const book=newBook();const changed=renameChapter(book,book.chapters[0].id,'山海旅途');
  assert.equal(changed.chapters[0].document.content![0].content![0].text,'山海旅途');
  assert.equal(changed.chapters[0].id,book.chapters[0].id);
});
