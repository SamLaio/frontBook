import { test } from 'node:test';
import assert from 'node:assert/strict';
import { defaultChapterTitle, unifyChapterNames } from '../src/chapter-names.ts';
import { newBook, blankDocument } from '../src/book-state.ts';

test('預設章名一致使用中文數字，含十位及零的情況', () => {
  for (const [number, title] of [[1,'第一章'],[2,'第二章'],[10,'第十章'],[11,'第十一章'],[20,'第二十章'],[101,'第一百零一章'],[1000,'第一千章']] as const) {
    assert.equal(defaultChapterTitle(number), title);
  }
});
test('既有數字預設章名及對應章首統一，自訂名稱保留且不修改來源', () => {
  const book = newBook(); book.chapters.push({ id:'second', title:'第 2 章', include_in_toc:true, document:blankDocument('第 2 章') });
  book.chapters.push({ id:'custom', title:'第 3 章：春天', include_in_toc:true, document:blankDocument('春天') });
  const result = unifyChapterNames(book);
  assert.equal(result.chapters[1].title, '第二章');
  assert.equal(result.chapters[1].document.content![0].content![0].text, '第二章');
  assert.equal(result.chapters[2].title, '第 3 章：春天');
  assert.equal(book.chapters[1].title, '第 2 章');
  assert.equal(unifyChapterNames(result), result);
});
