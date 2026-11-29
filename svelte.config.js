// Tauri doesn't have a Node.js server to do proper SSR
// so we use adapter-static with a fallback to index.html to put the site in SPA mode
// See: https://svelte.dev/docs/kit/single-page-apps
// See: https://v2.tauri.app/start/frontend/sveltekit/ for more info
import adapter from "@sveltejs/adapter-static";
import { vitePreprocess } from "@sveltejs/vite-plugin-svelte";

/** @type {import('@sveltejs/kit').Config} */
const config = {
  preprocess: vitePreprocess(),
  kit: {
    adapter: adapter({
      fallback: "index.html",
    }),
    // The service worker keeps the phone page usable offline. It's registered
    // from /m in a browser only (src/routes/m/+page.svelte), never in the
    // desktop app's webview.
    serviceWorker: { register: false },
    // Empty for the app. The web demo on GitHub Pages lives under /<repo>, so its
    // build sets FN_BASE_PATH (scripts/screenshots/build-web-demo.mjs).
    paths: { base: process.env.FN_BASE_PATH ?? "" },
  },
};

export default config;
