export async function formatSource(source: string, type: 'xhtml' | 'css') {
  const [{format}, html, postcss] = await Promise.all([
    import('prettier/standalone'), import('prettier/plugins/html'), import('prettier/plugins/postcss'),
  ]);
  return format(source, {
    parser: type === 'css' ? 'css' : 'html', plugins: [html, postcss],
    tabWidth: 2, printWidth: 100, htmlWhitespaceSensitivity: 'css',
  });
}
