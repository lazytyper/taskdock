import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

export default defineConfig({
  // Kompiliert Runes in `*.svelte.ts`, damit Stores direkt testbar sind.
  plugins: [svelte()],
  test: {
    include: ["src/tests/**/*.test.ts"],
    environment: "node",
  },
});
