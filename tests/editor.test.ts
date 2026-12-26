import { test } from 'node:test';
import assert from 'node:assert/strict';
import { EditorState, TextSelection } from 'prosemirror-state';
import { history, undo, redo, closeHistory } from 'prosemirror-history';
import { schema, rubyTransaction, sampleDocument } from '../src/editor-model.ts';

test('段落、標題與行內字型在編輯後仍保留原名，畫面優先選用書內字型', () => {
  const family='"書內明體", serif';
  const inline=schema.marks.fontFamily.create({font_family:"'Kai TC', cursive"});
  for(const type of ['paragraph','heading']){
    const block=schema.node(type,{font_family:family},schema.text('甲乙',[inline]));
    const state=EditorState.create({doc:schema.node('doc',null,[block])});
    const doc=schema.nodeFromJSON(state.tr.insertText('中',2).doc.toJSON());
    doc.check();
    const result=doc.firstChild!;
    assert.equal(result.attrs.font_family,family);
    assert.equal(result.firstChild?.text,'甲中乙');
    assert.ok(result.firstChild?.marks[0].eq(inline));
    assert.match(JSON.stringify(result.type.spec.toDOM!(result)),/frontBook:書內明體.*serif/);
    assert.match(JSON.stringify(inline.type.spec.toDOM!(inline,true)),/frontBook:Kai TC.*cursive/);
  }
});

test('選取中文建立 Ruby，復原與重做保留原文字', () => {
  let state = EditorState.create({
    doc: schema.node('doc', null, [schema.node('paragraph', null, schema.text('中文測試'))]),
    plugins: [history()],
  });
  state = state.apply(state.tr.setSelection(TextSelection.create(state.doc, 1, 3)));
  const dispatch = (tr: Parameters<typeof state.apply>[0]) => { state = state.apply(tr); };
  dispatch(closeHistory(rubyTransaction(state, 'ㄓㄨㄥ ㄨㄣˊ')));
  assert.equal(state.doc.firstChild?.firstChild?.type.name, 'ruby');
  assert.equal(state.doc.textContent, '中文測試');
  assert.equal(state.doc.firstChild?.firstChild?.attrs.annotation, 'ㄓㄨㄥ ㄨㄣˊ');
  assert.ok(undo(state, dispatch));
  assert.equal(state.doc.firstChild?.firstChild?.type.name, 'text');
  assert.ok(redo(state, dispatch));
  assert.equal(state.doc.firstChild?.firstChild?.type.name, 'ruby');
});

test('Ruby 拒絕空選取與跨段落選取，不修改原文件', () => {
  let state = EditorState.create({ doc: sampleDocument() });
  assert.throws(() => rubyTransaction(state, '註音'), /同一段/);
  state = state.apply(state.tr.setSelection(TextSelection.create(state.doc, 1, state.doc.content.size - 1)));
  assert.throws(() => rubyTransaction(state, '註音'), /同一段/);
});

test('Ruby 與罕用字 JSON 往返不失真', () => {
  const doc = schema.node('doc', null, [schema.node('paragraph', null, [
    schema.node('ruby', { annotation: '註音' }, schema.text('𠮷😀')),
  ])]);
  const copy = schema.nodeFromJSON(JSON.parse(JSON.stringify(doc.toJSON())));
  copy.check();
  assert.ok(copy.eq(doc));
});

test('套用 Ruby 保留原本的粗體', () => {
  let state = EditorState.create({ doc: schema.node('doc', null, [
    schema.node('paragraph', null, schema.text('文字', [schema.marks.strong.create()])),
  ]) });
  state = state.apply(state.tr.setSelection(TextSelection.create(state.doc, 1, 3)));
  state = state.apply(rubyTransaction(state, '註音'));
  assert.equal(state.doc.firstChild?.firstChild?.firstChild?.marks[0]?.type.name, 'strong');
});
