import { defineConfig } from 'vite';

export default defineConfig({
  clearScreen: false,
  build: {target:'es2022'},
  server: { watch: { ignored: ['**/src-tauri/**', '**/graft/**', '**/test-results/**'] } },
});
