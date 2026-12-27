// The apps link here and not to the form, so that the form can change without a new version of them.
const FORM = 'https://docs.google.com/forms/d/e/1FAIpQLSe0ShM_zjddepbPBPNoGBrp0kGb7J8QKXufXemEcbJBqS4VNA/viewform';
const PLACE = 'entry.1510380043';
const VERSION = 'entry.1484036219';
const PLACES = { phone: 'Android telefon', tv: 'Android TV', windows: 'Windows', web: 'Web / iPhone' };

/** The form with what the address says after its #: the place, the version and the device. */
export function formFor(hash) {
  const [place, ...rest] = hash.replace(/^#/, '').split('/');
  const form = new URL(FORM);
  if (Object.hasOwn(PLACES, place)) form.searchParams.set(PLACE, PLACES[place]);
  const about = rest.filter(Boolean).join(' · ').slice(0, 100);
  if (about) form.searchParams.set(VERSION, about);
  return form.href;
}

if (globalThis.document) {
  const form = formFor(location.hash);
  document.getElementById('form').href = form;
  location.replace(form);
}
