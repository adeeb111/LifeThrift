import { defineConfig, type Plugin } from "vite";
import { readdirSync } from "node:fs";

// The service worker lists every built file, so the app opens offline from the first visit.
function serviceWorker(): Plugin {
  return {
    name: "lt-sw",
    apply: "build",
    generateBundle(_, bundle) {
      const files = ["./", ...Object.keys(bundle), ...readdirSync("public")].map((f) => (f === "./" ? f : `./${f}`));
      const version = Date.now().toString(36);
      this.emitFile({
        type: "asset",
        fileName: "sw.js",
        source: `// Generated at build. Keeps the app's own files on the phone so it opens without a connection.
// Only this site's files; the summary itself lives in the browser's storage, locked.
const CACHE = "lt-${version}";
const FILES = ${JSON.stringify(files)};
self.addEventListener("install", (e) => e.waitUntil(caches.open(CACHE).then((c) => c.addAll(FILES)).then(() => self.skipWaiting())));
self.addEventListener("activate", (e) => e.waitUntil(
  caches.keys().then((ks) => Promise.all(ks.filter((k) => k !== CACHE).map((k) => caches.delete(k)))).then(() => self.clients.claim())));
// Cached copy first (instant, even on a weak signal); a new version arrives with the next build's worker.
self.addEventListener("fetch", (e) => {
  const u = new URL(e.request.url);
  if (e.request.method !== "GET" || u.origin !== location.origin) return;
  e.respondWith(caches.match(e.request, { ignoreSearch: true }).then((hit) => hit || fetch(e.request).catch(() => caches.match("./"))));
});
`,
      });
    },
  };
}

// Relative paths so the same build works at any address (GitHub Pages serves it under /LifeThrift/).
export default defineConfig({ base: "./", plugins: [serviceWorker()] });
