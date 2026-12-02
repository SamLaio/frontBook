import { test } from 'node:test';
import assert from 'node:assert/strict';
import { formatSource } from '../src/source-format.ts';

test('XHTML 自動排版保留行內文字及 Ruby 連接，不插入多餘空格', async () => {
  const source = '<html xmlns="http://www.w3.org/1999/xhtml"><head><title>書名</title></head><body><p>甲<strong>乙</strong><ruby>中文<rt>ㄓㄨㄥ ㄨㄣˊ</rt></ruby>丙</p></body></html>';
  const result = await formatSource(source, 'xhtml');
  assert.ok(result.split('\n').length > 3);
  const paragraph = result.match(/<p\s*>([\s\S]*?)<\/p\s*>/)![1];
  assert.equal(paragraph.replace(/<[^>]*>/g, '').trim(), '甲乙中文ㄓㄨㄥ ㄨㄣˊ丙');
  assert.equal(await formatSource(result, 'xhtml'), result);
});

test('CSS 樣板可格式化並再次執行保持一致', async () => {
  const result = await formatSource('body{font-size:20px;line-height:1.9}ruby rt{font-size:.5em}', 'css');
  assert.ok(result.includes('\n  font-size: 20px;'));
  assert.equal(await formatSource(result, 'css'), result);
});
