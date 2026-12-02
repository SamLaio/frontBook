import { test } from 'node:test';
import assert from 'node:assert/strict';
import { newBook, BookHistory, removeChapter, moveChapter } from '../src/book-state.ts';

test('章節刪除與重排可用同一歷程復原，文字輸入可分組', () => {
  const book = newBook();
  const second = { ...book.chapters[0], id: 'chapter-two', title: '第二章' };
  const history = new BookHistory({ ...book, chapters: [...book.chapters, second] });
  history.commit(moveChapter(history.current, second.id, -1));
  assert.equal(history.current.chapters[0].id, second.id);
  history.undo();
  assert.equal(history.current.chapters[1].id, second.id);
  history.commit(removeChapter(history.current, second.id));
  assert.equal(history.current.chapters.length, 1);
  history.undo();
  assert.equal(history.current.chapters.length, 2);
  history.redo();
  assert.equal(history.current.chapters.length, 1);
});

test('拒絕刪除最後一章及仍被連結引用的章節', () => {
  const book = newBook();
  assert.throws(() => removeChapter(book, book.chapters[0].id), /最後/);
  const chapter = { ...book.chapters[0], id: 'chapter-two', title: '第二章' };
  book.chapters.push(chapter);
  book.chapters[0].document.content = [{ type:'paragraph', attrs:{id:'p-one',style:'body'},content:[{type:'text',text:'第二章',marks:[{type:'link',attrs:{href:'chapter:chapter-two'}}]}]}];
  assert.throws(() => removeChapter(book, chapter.id), /連結/);
});

test('同一次組字不因候選停留超過 600 ms 而分裂復原', context => {
  let now = 1000;
  context.mock.method(Date, 'now', () => now);
  const original = newBook();
  const history = new BookHistory(original);
  history.commit({ ...original, metadata: { ...original.metadata, title: 'L' } }, 'chapter:ime-1');
  now += 5000;
  const committed = { ...original, metadata: { ...original.metadata, title: '六' } };
  history.commit(committed, 'chapter:ime-1');
  history.undo();
  assert.deepEqual(history.current, original);
  history.redo();
  assert.deepEqual(history.current, committed);
});
