export async function formatSource(source: string, type: 'xhtml' | 'css') {
  // 原始碼會寫回正文，只在產生的區塊之間換行，保留段內空白與註腳回鏈。
  if(type==='xhtml')return source.replace(/>\s*(?=<(?:[?!]|\/?(?:html|head|title|link|body|section|aside|ul|ol|li|blockquote|table|tbody|tr|td|th)\b|(?:h[123]|p|figure)\b))/gi,'>\n');
  const [{format},postcss] = await Promise.all([import('prettier/standalone'),import('prettier/plugins/postcss')]);
  return format(source, {
    parser: 'css', plugins: [postcss],
    tabWidth: 2, printWidth: 100, htmlWhitespaceSensitivity: 'css',
  });
}
