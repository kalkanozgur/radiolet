// Fake station: /drop sends a short clip then hangs up, /live never ends, /titled also names songs.
// Usage: node drop-server.js <clip.mp3> <log file>
const fs = require('fs'), [, , clipPath, log] = process.argv, clip = fs.readFileSync(clipPath), t0 = Date.now();
const note = m => fs.appendFileSync(log, `${((Date.now() - t0) / 1000).toFixed(1)}s ${m}\n`);
require('http').createServer((q, r) => {
  note(`open ${q.url}`);
  r.on('close', () => note(`close ${q.url}`));
  const titled = q.url === '/titled', every = 8000;
  r.writeHead(200, { 'Content-Type': 'audio/mpeg', ...(titled && { 'icy-metaint': every }) });
  if (titled) {
    // One second of audio per second after a 4 s start; the song changes after 6 s.
    const began = Date.now(); let sent = 0;
    const block = () => {
      const text = Buffer.from(`StreamTitle='Adı satıra sığmayacak kadar uzun bir sanatçı topluluğu - Şarkı & ${sent < 160000 ? 1 : 2}';`), size = Math.ceil(text.length / 16);
      const audio = Uint8Array.from({ length: every }, (_, i) => clip[(sent + i) % clip.length]);
      r.write(Buffer.concat([audio, Buffer.from([size]), text, Buffer.alloc(size * 16 - text.length)])); sent += every;
    };
    const timer = setInterval(() => { while (sent < 64000 + (Date.now() - began) * 16) block(); }, 200);
    return r.on('close', () => clearInterval(timer));
  }
  // About 5 s of audio; the download length varies, so cut it.
  if (q.url === '/drop') return r.write(clip.subarray(0, 40000)), setTimeout(() => r.destroy(), 2000);
  r.write(clip);
  const loop = setInterval(() => r.write(clip), 3000);
  r.on('close', () => clearInterval(loop));
}).listen(18099, '127.0.0.1');
// In case the test cannot stop it; longer than the test takes.
setTimeout(() => process.exit(), 300000);
