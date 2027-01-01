// The key comes in the fragment, which no server sees.
const reply = new URLSearchParams(location.hash.slice(1) || location.search);
history.replaceState(null, '', location.pathname);
const state = reply.get('state');
if (state && /^[0-9a-f]{32}$/.test(state)) {
  const channel = new BroadcastChannel('radiolet-' + state);
  channel.postMessage(Object.fromEntries(reply));
  channel.close();
  window.close();
}
