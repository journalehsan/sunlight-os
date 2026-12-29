// Run from the repository root. QEMU user networking reaches this same
// loopback listener via 10.0.2.2. No directory serving or URL-to-path joins.
import { createServer } from 'node:http';
import { createReadStream, statSync } from 'node:fs';
import { createHash } from 'node:crypto';

const files = new Map();
for (const [route, path, digest] of [
  ['/first-light.avi', 'target/sunscene-01b/First Light.avi', '3e41b78caeedd0f31bb83c9abf356cbde4ee5993edadae166571cd0027d2f1f2'],
  ['/blue-world.avi', 'target/sunscene-01b/Blue World.avi', 'f3c190f1bc4f6fb579045ed48bc227465e11c8a5070c270a18166f2abe4db786'],
  ['/gallery.html', new URL('gallery.html', import.meta.url)],
  ['/errors.html', new URL('errors.html', import.meta.url)],
]) {
  const hash = createHash('sha256');
  for await (const chunk of createReadStream(path)) hash.update(chunk);
  const actual = hash.digest('hex');
  if (digest && digest !== actual) throw Error('Unexpected sample ' + route);
  files.set(route, {path, size: statSync(path).size, tag: '"' + actual + '"'});
}
files.set('/invalid.avi', {size: 32, tag: '"invalid"'});
createServer((req, res) => {
  const route = req.url === '/' ? '/gallery.html' : req.url;
  const file = files.get(route);
  const reject = code => res.writeHead(code, {'Content-Length': 0}).end();
  if (req.method !== 'GET' || !file || !/^(127\.0\.0\.1|10\.0\.2\.2):8765$/.test(req.headers.host)) return reject(404);
  const {size, path, tag} = file;
  const media = route.endsWith('.avi');
  let start = 0, end = size - 1;
  if (media) {
    const range = /^bytes=(\d+)-(\d+)$/.exec(req.headers.range || '');
    if (!range || (req.headers['if-range'] && req.headers['if-range'] !== tag)) return reject(416);
    start = Number(range[1]);
    end = Math.min(end, Number(range[2]));
    if (start > end || end - start >= 131072) return reject(416);
    res.setHeader('Content-Range', `bytes ${start}-${end}/${size}`);
  }
  console.log(Date.now(), req.headers.host, route, start, end);
  res.writeHead(media ? 206 : 200, {'Content-Type': media ? 'video/x-msvideo' : 'text/html',
    'Content-Length': end - start + 1, 'ETag': tag, 'Connection': 'close'});
  if (!path) return res.end(Buffer.alloc(end - start + 1));
  const stream = createReadStream(path, {start, end});
  res.on('close', () => stream.destroy());
  stream.on('error', () => res.destroy()).pipe(res);
}).listen(8765, '127.0.0.1');
