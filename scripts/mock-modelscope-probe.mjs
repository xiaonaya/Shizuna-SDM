// Mimics modelscope.cn's /resolve/ endpoint behaviour:
//   HEAD  -> 200, no Content-Length, no Accept-Ranges
//   Range -> 206, Content-Length = requested length, Content-Range carries the real total
// Used to guard the probe() regression that produced 1-byte "completed" files.
import http from "node:http";

const port = Number(process.argv[2] ?? 8790);
const TOTAL = 5 * 1024 * 1024;
const payload = Buffer.alloc(TOTAL, 0x41);
payload.write("GGUF", 0, "ascii");

const server = http.createServer((req, res) => {
  const range = req.headers.range;

  if (req.method === "HEAD") {
    // Deliberately omit length-ish headers.
    res.writeHead(200, { "Content-Type": "application/octet-stream" });
    res.end();
    return;
  }

  if (range) {
    const m = /bytes=(\d+)-(\d*)/.exec(range);
    if (!m) {
      res.writeHead(416, { "Content-Range": `bytes */${TOTAL}` });
      res.end();
      return;
    }
    const start = Number(m[1]);
    const end = m[2] ? Math.min(Number(m[2]), TOTAL - 1) : TOTAL - 1;
    if (start >= TOTAL) {
      res.writeHead(416, { "Content-Range": `bytes */${TOTAL}` });
      res.end();
      return;
    }
    res.writeHead(206, {
      "Content-Type": "application/octet-stream",
      "Content-Length": String(end - start + 1),
      "Content-Range": `bytes ${start}-${end}/${TOTAL}`,
      "Accept-Ranges": "bytes",
    });
    res.end(payload.subarray(start, end + 1));
    return;
  }

  res.writeHead(200, {
    "Content-Type": "application/octet-stream",
    "Content-Length": String(TOTAL),
  });
  res.end(payload);
});

server.listen(port, "127.0.0.1", () => {
  console.log(`mock modelscope probe server on http://127.0.0.1:${port}/file`);
});
