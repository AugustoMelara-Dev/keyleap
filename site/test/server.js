// Serves target/site the way GitHub Pages does: under the name of the project.
"use strict";

const fs = require("node:fs");
const http = require("node:http");
const path = require("node:path");

const TYPES = {
  ".html": "text/html; charset=utf-8",
  ".css": "text/css",
  ".js": "text/javascript",
  ".wasm": "application/wasm",
  ".png": "image/png",
  ".woff2": "font/woff2",
};

/** Resolves to the address of the page and a function that stops the server. */
exports.serve = (folder) =>
  new Promise((resolve) => {
    const server = http.createServer((request, response) => {
      const { pathname } = new URL(request.url, "http://localhost");
      let file = path.join(folder, path.normalize(pathname.replace(/^\/keyleap\//, "/")));
      if (file.endsWith(path.sep)) file += "index.html";
      const known = pathname.startsWith("/keyleap/") && file.startsWith(folder) && fs.existsSync(file);
      response.writeHead(known ? 200 : 404, { "content-type": TYPES[path.extname(file)] ?? "text/plain" });
      response.end(known ? fs.readFileSync(file) : "not here");
    });
    server.listen(0, "127.0.0.1", () =>
      resolve({ address: `http://127.0.0.1:${server.address().port}/keyleap/`, stop: () => server.close() }),
    );
  });
