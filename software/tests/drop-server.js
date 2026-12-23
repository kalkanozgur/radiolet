// Fake station: /drop sends a short clip then hangs up, /live never ends.
// Usage: node drop-server.js <clip.mp3> <log file>
const fs = require('fs'), [, , clipPath, log] = process.argv, clip = fs.readFileSync(clipPath), t0 = Date.now();
const note = m => fs.appendFileSync(log, `${((Date.now() - t0) / 1000).toFixed(1)}s ${m}\n`);
require('http').createServer((q, r) => {
  if (q.headers['icy-metadata']) return r.end(); // title poll, not the player
  note(`open ${q.url}`);
  r.on('close', () => note(`close ${q.url}`));
  r.writeHead(200, { 'Content-Type': 'audio/mpeg' });
  // About 5 s of audio; the download length varies, so cut it.
  if (q.url === '/drop') return r.write(clip.subarray(0, 40000)), setTimeout(() => r.destroy(), 2000);
  r.write(clip);
  const loop = setInterval(() => r.write(clip), 3000);
  r.on('close', () => clearInterval(loop));
}).listen(18099, '127.0.0.1');
setTimeout(() => process.exit(), 150000);
