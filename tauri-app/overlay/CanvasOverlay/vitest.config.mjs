// Own config so vitest does not pick up the parent tauri-app/vite.config.ts.
import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    include: ["tests/**/*.test.ts"],
    setupFiles: ["tests/setup-storage.ts"],
  },
});
