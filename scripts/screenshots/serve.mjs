// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
// Serve the built frontend (build/, SPA fallback) and forward /api/* to the dev
// portal, which serves no frontend of its own under test. See README.md here.
// usage: node serve.mjs <buildDir> <portalPort> <listenPort>
// With DEMO_TOKEN set (a device token from dev_portal), the desktop page gets
// demo-ipc.js injected, so it runs in any browser window (see open-demo.sh). /m,
// the phone view, is left as it is: it pairs from /m#t=<token>.
import http from "node:http";
import fs from "node:fs";
import path from "node:path";

const [dir, portalPort, listenPort] = process.argv.slice(2);
const buildDir = path.resolve(dir);
const demoToken = process.env.DEMO_TOKEN;
const demoScript = demoToken
  ? fs.readFileSync(new URL("./demo-ipc.js", import.meta.url), "utf8").replace("__DEMO_TOKEN__", JSON.stringify(demoToken))
  : null;
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".png": "image/png", ".svg": "image/svg+xml", ".woff2": "font/woff2", ".wasm": "application/wasm", ".webmanifest": "application/manifest+json" };

http
  .createServer((req, res) => {
    if (req.url.startsWith("/api/")) {
      const p = http.request({ host: "127.0.0.1", port: portalPort, path: req.url, method: req.method, headers: req.headers }, (r) => {
        res.writeHead(r.statusCode, r.headers);
        r.pipe(res);
      });
      p.on("error", () => { res.writeHead(502); res.end(); });
      req.pipe(p);
      return;
    }
    const url = decodeURIComponent(req.url.split("?")[0]);
    if (demoScript && url === "/__demo-ipc.js") {
      res.writeHead(200, { "Content-Type": "text/javascript", "Cache-Control": "no-store" });
      return res.end(demoScript);
    }
    let f = path.join(buildDir, url);
    if (!f.startsWith(path.resolve(buildDir)) || !fs.existsSync(f) || fs.statSync(f).isDirectory()) f = path.join(buildDir, "index.html");
    if (demoScript && f.endsWith(".html") && !/^\/m(\/|$)/.test(url)) {
      const html = fs.readFileSync(f, "utf8").replace("<head>", '<head><script src="/__demo-ipc.js"></script>');
      res.writeHead(200, { "Content-Type": "text/html", "Cache-Control": "no-store" });
      return res.end(html);
    }
    res.writeHead(200, { "Content-Type": types[path.extname(f)] ?? "application/octet-stream" });
    fs.createReadStream(f).pipe(res);
  })
  .listen(Number(listenPort), "127.0.0.1");
