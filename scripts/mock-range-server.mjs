/**
 * Dev-only mock file server with HTTP Range support.
 *
 *   node scripts/mock-range-server.mjs [port] [sizeMB]
 *
 * Serves http://127.0.0.1:<port>/file and /file-slow (throttled), useful for
 * testing pause/resume and multi-connection downloads without the internet.
 */
import http from "node:http";

const port = Number(process.argv[2] || 8787);
const sizeMB = Number(process.argv[3] || 24);
const size = sizeMB * 1024 * 1024;
const data = Buffer.alloc(size);
for (let i = 0; i < size; i++) {
  data[i] = (i * 31 + 7) & 0xff;
}

function parseRange(header, total) {
  const match = /^bytes=(\d+)-(\d*)$/.exec(header || "");
  if (!match) return null;
  const start = Number(match[1]);
  const end = match[2] ? Number(match[2]) : total - 1;
  return { start, end: Math.min(end, total - 1) };
}

const server = http.createServer(async (req, res) => {
  const url = new URL(req.url || "/", `http://127.0.0.1:${port}`);
  if (url.pathname !== "/file" && url.pathname !== "/file-slow") {
    res.writeHead(404).end("not found");
    return;
}

  const slow = url.pathname === "/file-slow";
  const range = parseRange(req.headers.range, size);
  res.setHeader("Content-Disposition", `attachment; filename="${url.searchParams.get("name") || "sdm-demo.bin"}"`);
  res.setHeader("Content-Type", "application/octet-stream");
  res.setHeader("Accept-Ranges", "bytes");
  res.setHeader("ETag", `"sdm-demo-${size}"`);
  res.setHeader("Last-Modified", "Wed, 01 Jan 2025 00:00:00 GMT");
  res.setHeader("Cache-Control", "no-store");

  let start = 0;
  let end = size - 1;
  if (range) {
    if (range.start >= size) {
      res.writeHead(416, { "Content-Range": `bytes */${size}` }).end();
      return;
    }
    start = range.start;
    end = range.end;
    res.writeHead(206, {
      "Content-Range": `bytes ${start}-${end}/${size}`,
      "Content-Length": end - start + 1,
    });
  } else {
    res.writeHead(200, { "Content-Length": size });
  }

  if (req.method === "HEAD") {
    res.end();
    return;
  }

  const slice = data.subarray(start, end + 1);
  if (!slow) {
    res.end(slice);
    return;
  }
  // Throttled trickle so pause/resume is observable.
  const CHUNK = 64 * 1024;
  for (let offset = 0; offset < slice.length; offset += CHUNK) {
    if (res.destroyed) return;
    res.write(slice.subarray(offset, Math.min(offset + CHUNK, slice.length)));
    await new Promise((resolve) => setTimeout(resolve, 120));
  }
  res.end();
});

server.listen(port, "127.0.0.1", () => {
  console.log(`mock: http://127.0.0.1:${port}/file  (${sizeMB} MiB, Range enabled)`);
  console.log(`slow: http://127.0.0.1:${port}/file-slow (throttled)`);
});
