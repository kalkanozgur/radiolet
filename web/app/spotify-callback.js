const reply = new URLSearchParams(location.search);
history.replaceState(null, '', location.pathname);
const state = reply.get('state');
if (state && /^[\w-]{43}$/.test(state)) {
  const channel = new BroadcastChannel('radiolet-' + state);
  channel.postMessage({ state, code: reply.get('code'), error: reply.get('error') });
  channel.close();
  window.close();
}
