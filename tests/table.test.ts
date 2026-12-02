import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createTable} from '../src/table.ts';
import {schema} from '../src/editor-model.ts';
test('建立矩形表格、表頭與穩定 ID，JSON 往返不變',()=>{
  const table=createTable(3,2,true,1,100);assert.equal(table.childCount,3);assert.equal(table.firstChild!.childCount,2);
  assert.equal(table.firstChild!.firstChild!.attrs.header,true);assert.equal(table.child(1).firstChild!.attrs.header,false);
  const ids=new Set<string>();table.descendants(node=>{assert.ok(node.attrs.id);assert.ok(!ids.has(node.attrs.id));ids.add(node.attrs.id);});
  assert.deepEqual(schema.nodeFromJSON(table.toJSON()).toJSON(),table.toJSON());
});
test('拒絕過大、非整數及非法表格設定',()=>{assert.throws(()=>createTable(21,2,true,1,100));assert.throws(()=>createTable(2,1.5,true,1,100));assert.throws(()=>createTable(2,2,true,4,100));});
