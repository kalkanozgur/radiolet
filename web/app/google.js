// Google sign-in and the app's own files in the user's Drive (ADR-0015). No key is kept beyond the tab.
import { newId } from './lists.js';

const CLIENT = '929098743248-i6oqi9qitsmrd88fbajgevki19v35per.apps.googleusercontent.com';
const SCOPE = 'https://www.googleapis.com/auth/drive.file';
const DRIVE = 'https://www.googleapis.com/drive/v3/';
const UPLOAD = 'https://www.googleapis.com/upload/drive/v3/files/';
const FOLDER = 'application/vnd.google-apps.folder';
const FIELDS = 'id,name,mimeType,size,md5Checksum,modifiedTime';

/** Opens Google's page; resolves to { token, until }. Must be called from a press. */
export async function signIn(email = '') {
  const redirect = new URL('google-callback.html', location.href).href.split('?')[0];
  const state = newId() + newId();
  const url = 'https://accounts.google.com/o/oauth2/v2/auth?' + new URLSearchParams({
    client_id: CLIENT, redirect_uri: redirect, response_type: 'token', scope: SCOPE, state,
    // The same account again, without choosing it.
    ...(email ? { login_hint: email } : { prompt: 'select_account' }),
  });
  const channel = new BroadcastChannel('radiolet-' + state);
  let timer;
  try {
    const popup = window.open(url, '_blank', 'popup,width=520,height=720');
    if (!popup) throw new Error('popup');
    const reply = await new Promise((done, fail) => {
      channel.onmessage = (event) => done(event.data);
      timer = setTimeout(() => fail(new Error('denied')), 300_000);
    });
    // The user may leave the one permission unticked.
    if (reply.state !== state || !reply.access_token || !reply.scope?.split(' ').includes(SCOPE)) throw new Error('denied');
    return { token: reply.access_token, until: Date.now() + (Number(reply.expires_in) - 60) * 1000 };
  } finally {
    clearTimeout(timer);
    channel.close();
  }
}

export function drive(token) {
  async function ask(url, options = {}) {
    const answer = await fetch(url, { ...options, cache: 'no-store', referrerPolicy: 'no-referrer', signal: AbortSignal.timeout(20_000),
      headers: { Authorization: `Bearer ${token}`, ...options.headers } });
    if (!answer.ok) throw new Error(String(answer.status));
    return answer;
  }
  const json = async (...request) => (await ask(...request)).json();
  const send = (method, url, body) => json(url, { method, headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
  return {
    /** Who signed in: { id, email }. */
    async account() {
      const { user } = await json(`${DRIVE}about?fields=user(permissionId,emailAddress)`);
      return { id: String(user.permissionId), email: String(user.emailAddress ?? '') };
    },
    /** The app's files and folder. shortcut: the first 100, go on with nextPageToken if anyone has more devices. */
    files: async () => (await json(`${DRIVE}files?${new URLSearchParams({ q: 'trashed = false', pageSize: '100', fields: `files(${FIELDS})` })}`)).files,
    text: async (id) => (await ask(`${DRIVE}files/${encodeURIComponent(id)}?alt=media`)).text(),
    folder: (name) => send('POST', `${DRIVE}files?fields=${FIELDS}`, { name, mimeType: FOLDER }),
    create: (name, folder) => send('POST', `${DRIVE}files?fields=${FIELDS}`, { name, mimeType: 'text/plain', parents: [folder] }),
    write: (id, text) => json(`${UPLOAD}${encodeURIComponent(id)}?uploadType=media&fields=${FIELDS}`, { method: 'PATCH', headers: { 'Content-Type': 'text/plain' }, body: text }),
    /** To the trash, where the user can still get it back. */
    trash: (id) => send('PATCH', `${DRIVE}files/${encodeURIComponent(id)}`, { trashed: true }),
  };
}

export const isFolder = (file) => file.mimeType === FOLDER;
