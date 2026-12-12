// Adapted from bunny-holes/saseon, site/vite.config.ts (MIT).
import { defineConfig, lazyPlugins } from "vite-plus";
import { paraglideVitePlugin } from "@inlang/paraglide-js";
import tailwindcss from "@tailwindcss/vite";
import adapter from "@sveltejs/adapter-static";
import { sveltekit } from "@sveltejs/kit/vite";

export default defineConfig({
  fmt: {},
  lint: {
    jsPlugins: [{ name: "vite-plus", specifier: "vite-plus/oxlint-plugin" }],
    rules: { "vite-plus/prefer-vite-plus-imports": "error" },
    options: { typeAware: true, typeCheck: true },
  },
  // The page reads the draft, fonts and documents from the repository around it.
  // Both lockfiles install Svelte. The draft and its host must share one context.
  resolve: { dedupe: ["svelte"] },
  server: { fs: { allow: [".."] } },
  plugins: lazyPlugins(() => [
    tailwindcss(),
    sveltekit({
      compilerOptions: {
        // Force runes mode for the project, except for libraries. Can be removed in svelte 6.
        runes: ({ filename }) =>
          filename.split(/[/\\]/).includes("node_modules") ? undefined : true,
      },
      adapter: adapter(),
    }),
    paraglideVitePlugin({ project: "./project.inlang" }),
  ]),
});
