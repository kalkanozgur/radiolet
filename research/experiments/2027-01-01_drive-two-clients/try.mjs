// Do two OAuth clients of one Google project share their Drive files? (ADR-0015)
// Usage: node try.mjs <desktop client file> <TV client file> [hidden]   the JSON files the Google console downloads
// `hidden` tries the hidden app folder (Google refuses it on the TV); otherwise an ordinary file of the app.
// The tokens stay in memory, and the test file is deleted at the end.
import { createHash, randomBytes } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { createServer } from 'node:http';

const SPACE = process.argv[4] === 'hidden' ? 'appDataFolder' : 'drive';
const SCOPE = `https://www.googleapis.com/auth/${SPACE === 'drive' ? 'drive.file' : 'drive.appdata'}`;
const FILES = 'https://www.googleapis.com/drive/v3/files';
const [desktop, tv] = await Promise.all(process.argv.slice(2, 4).map(async (path) => {
  const { client_id: id, client_secret: secret } = Object.values(JSON.parse(await readFile(path, 'utf8')))[0];
  return { id, secret };
}));
if (!tv) throw new Error('usage: node try.mjs <desktop client file> <TV client file>');

async function post(url, fields) {
  const answer = await fetch(url, { method: 'POST', body: new URLSearchParams(fields) });
  return answer.json();
}

async function drive(token, url, options = {}) {
  const answer = await fetch(url, { ...options, headers: { authorization: `Bearer ${token}`, ...options.headers } });
  if (!answer.ok) throw new Error(`Drive ${answer.status}: ${await answer.text()}`);
  return answer;
}

/** As Windows would: the browser comes back to this computer, with PKCE. */
async function signInDesktop() {
  const [verifier, state] = [randomBytes(32), randomBytes(16)].map((b) => b.toString('base64url'));
  const server = createServer();
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  const back = `http://127.0.0.1:${server.address().port}`;
  const query = new URLSearchParams({
    client_id: desktop.id, redirect_uri: back, response_type: 'code', scope: SCOPE, state,
    code_challenge: createHash('sha256').update(verifier).digest('base64url'), code_challenge_method: 'S256',
  });
  console.log(`\n1) Masaüstü istemcisi. Tarayıcıda aç ve izin ver:\nhttps://accounts.google.com/o/oauth2/v2/auth?${query}\n`);
  const code = await new Promise((done, fail) => {
    server.on('request', (request, response) => {
      const got = new URL(request.url, back).searchParams;
      // The browser also asks for an icon.
      if (!got.has('code') && !got.has('error')) return response.writeHead(404).end();
      response.end('Tamam, terminale don.');
      if (got.get('state') !== state || !got.has('code')) fail(new Error(got.get('error') ?? 'wrong state'));
      else done(got.get('code'));
    });
  });
  server.close();
  return post('https://oauth2.googleapis.com/token', { client_id: desktop.id, client_secret: desktop.secret, code, code_verifier: verifier, grant_type: 'authorization_code', redirect_uri: back });
}

/** As the television would: a short code, allowed on another device. */
async function signInTv() {
  const asked = await post('https://oauth2.googleapis.com/device/code', { client_id: tv.id, scope: SCOPE });
  if (!asked.device_code) return asked;
  console.log(`\n2) TV istemcisi. ${asked.verification_url} adresinde AYNI hesapla bu kodu gir: ${asked.user_code}\n`);
  let wait = asked.interval;
  for (const end = Date.now() + asked.expires_in * 1000; Date.now() < end;) {
    await new Promise((done) => setTimeout(done, wait * 1000));
    const got = await post('https://oauth2.googleapis.com/token', { client_id: tv.id, client_secret: tv.secret, device_code: asked.device_code, grant_type: 'urn:ietf:params:oauth:grant-type:device_code' });
    if (got.error === 'slow_down') wait += 5;
    else if (got.error !== 'authorization_pending') return got;
  }
  return { error: 'expired' };
}

function tokenOf(answer, name) {
  if (!answer.access_token) throw new Error(`${name}: ${answer.error} ${answer.error_description ?? ''}`);
  console.log(`${name}: giriş tamam; yenileme anahtarı ${answer.refresh_token ? 'var' : 'YOK'}`);
  return answer.access_token;
}

const first = tokenOf(await signInDesktop(), 'Masaüstü');
const name = `radiolet-test-${randomBytes(4).toString('hex')}.txt`;
const made = await (await drive(first, FILES, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ name, parents: [SPACE === 'drive' ? 'root' : SPACE] }) })).json();
try {
  await drive(first, `https://www.googleapis.com/upload/drive/v3/files/${made.id}?uploadType=media`, { method: 'PATCH', body: 'merhaba' });
  const second = tokenOf(await signInTv(), 'TV');
  const seen = await (await drive(second, `${FILES}?spaces=${SPACE}&fields=files(id,name)`)).json();
  const found = seen.files.find((f) => f.id === made.id);
  const text = found && (await (await drive(second, `${FILES}/${found.id}?alt=media`)).text());
  console.log(text === 'merhaba' ? '\nSONUÇ: TV, masaüstünün dosyasını GÖRÜYOR. Dosyalar ortak.' : `\nSONUÇ: TV dosyayı GÖRMÜYOR (${seen.files.length} dosya).`);
} finally {
  await drive(first, `${FILES}/${made.id}`, { method: 'DELETE' });
  console.log('Deneme dosyası silindi.');
}
