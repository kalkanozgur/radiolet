// What Android gives for free: popup menus, questions, toasts and moving with arrow keys.
import { t } from './i18n.js';

const $ = (id) => document.getElementById(id);

export function element(tag, properties = {}, ...children) {
  const made = Object.assign(document.createElement(tag), properties);
  made.append(...children);
  return made;
}

export function icon(name) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  const use = document.createElementNS('http://www.w3.org/2000/svg', 'use');
  use.setAttribute('href', `#i-${name}`);
  svg.append(use);
  return svg;
}

/** A popup menu at `anchor`; items are { text, run, checked? }. */
export function menu(anchor, items, title = '') {
  const popup = $('popup');
  anchor.focus({ preventScroll: true });
  popup.replaceChildren(
    ...(title ? [element('h2', {}, title)] : []),
    ...items.map(({ text, run, checked }) => {
      const button = element('button', { type: 'button' }, text);
      if (checked !== undefined) {
        button.setAttribute('role', 'menuitemcheckbox');
        button.setAttribute('aria-checked', checked);
      }
      button.onclick = () => {
        popup.close();
        run();
      };
      return button;
    }),
  );
  popup.showModal();
  // Beside what opened it, kept on the screen.
  const from = anchor.getBoundingClientRect();
  const size = popup.getBoundingClientRect();
  popup.style.left = `${Math.max(8, Math.min(from.right - size.width, innerWidth - size.width - 8))}px`;
  popup.style.top = `${Math.max(8, Math.min(from.bottom, innerHeight - size.height - 8))}px`;
}

/** A question with buttons; resolves to the chosen answer, or null. */
export function ask(question, answers) {
  const dialog = $('ask');
  $('question').textContent = question;
  return new Promise((done) => {
    let chosen = null;
    $('answers').replaceChildren(
      ...answers.map((answer) =>
        element('button', {
          type: 'button',
          textContent: answer,
          onclick: () => {
            chosen = answer;
            dialog.close();
          },
        }),
      ),
    );
    // The event comes late: a question asked meanwhile must not take it for its own.
    dialog.onclose = () => dialog.open || done(chosen);
    dialog.showModal();
  });
}

/**
 * A titled list to pick from; options are [value, name]. Resolves to the picked value,
 * to the ticked ones when `now` is a list, or to null.
 */
export function choose(title, options, now, most = Infinity, action) {
  const many = Array.isArray(now);
  const ticked = new Set(many ? now : [now]);
  const dialog = $('choose');
  return new Promise((done) => {
    let answer = null;
    const finish = (value) => {
      answer = value;
      dialog.close();
    };
    const rows = options.map(([value, name]) => {
      const row = element('button', { type: 'button', className: 'pick' }, name);
      row.setAttribute('role', many ? 'checkbox' : 'radio');
      row.setAttribute('aria-checked', ticked.has(value));
      row.onclick = () => {
        if (!many) return finish(value);
        if (!ticked.delete(value)) ticked.add(value);
        row.setAttribute('aria-checked', ticked.has(value));
        limit();
      };
      return row;
    });
    // With enough ticked, the others wait until one is taken back.
    const submit = element('button', { type: 'button', onclick: () => save() }, action ?? t('Kaydet'));
    const limit = () => {
      submit.disabled = Boolean(action && !ticked.size);
      rows.forEach((row, i) => (row.disabled = ticked.size >= most && !ticked.has(options[i][0])));
    };
    limit();
    const list = element('div', { className: 'picks' }, ...rows);
    list.setAttribute('role', many ? 'group' : 'radiogroup');
    list.setAttribute('aria-labelledby', 'choose-title');
    const button = (words, run) => element('button', { type: 'button', onclick: run }, words);
    // In the order of the options, whatever the order of ticking.
    const save = () => finish(options.map(([value]) => value).filter((value) => ticked.has(value)));
    dialog.replaceChildren(
      element('h2', { id: 'choose-title' }, title),
      list,
      element('div', { className: 'actions' }, button(t('Vazgeç'), () => dialog.close()), ...(many ? [submit] : [])),
    );
    dialog.onclose = () => dialog.open || done(answer);
    dialog.showModal();
    (rows.find((row) => row.getAttribute('aria-checked') === 'true') ?? rows[0]).focus();
  });
}

/** A name to type; resolves to it, or to null. */
export function askText(title, value = '') {
  const dialog = $('choose');
  return new Promise((done) => {
    let answer = null;
    const input = element('input', { value, maxLength: 40, autocomplete: 'off', ariaLabel: title });
    const form = element(
      'form',
      { method: 'dialog', onsubmit: () => void (answer = input.value) },
      input,
      element('div', { className: 'actions' }, element('button', { type: 'button', onclick: () => dialog.close() }, t('Vazgeç')), element('button', {}, t('Kaydet'))),
    );
    dialog.replaceChildren(element('h2', { id: 'choose-title' }, title), form);
    dialog.onclose = () => dialog.open || done(answer);
    dialog.showModal();
    input.focus();
    input.select();
  });
}

let hide = 0;
export function toast(text) {
  $('toast').textContent = text;
  $('toast').hidden = false;
  clearTimeout(hide);
  hide = setTimeout(() => ($('toast').hidden = true), 2500);
}

// A click beside a menu closes it.
$('popup').addEventListener('click', (event) => event.target === $('popup') && $('popup').close());

const focusable = 'button, input, select, a[href], [tabindex="0"]';
const ARROWS = { ArrowUp: [0, -1], ArrowDown: [0, 1], ArrowLeft: [-1, 0], ArrowRight: [1, 0] };

/** Arrow keys walk to the nearest control that way, as a remote does on Android. */
export function arrows(event) {
  const way = ARROWS[event.key];
  if (!way || event.ctrlKey || event.altKey || event.metaKey) return false;
  const from = document.activeElement;
  // Left and right belong to the text box, the slider and the closed choice.
  if (['INPUT', 'SELECT'].includes(from?.tagName) && way[0]) return false;
  const scope = from.closest('dialog[open]') ?? document.querySelector('dialog[open]') ?? document.querySelector('.screen:not([hidden])');
  const all = [...scope.querySelectorAll(focusable)].filter((e) => !e.disabled && e.getClientRects().length);
  if (!all.length) return false;
  event.preventDefault();
  if (!all.includes(from)) {
    all[0].focus();
    return true;
  }
  if (way[1] < 0 && from.matches('#list li:first-child *')) {
    // A television has the card above the list.
    const above = 'tv' in document.documentElement.dataset ? all.find((e) => e.id === 'keep') ?? all.find((e) => e.id === 'like') ?? all.find((e) => e.id === 'share-current') : null;
    (above ?? $('open-search')).focus();
    return true;
  }
  const a = from.getBoundingClientRect();
  let best = null;
  let least = Infinity;
  for (const other of all) {
    if (other === from) continue;
    const b = other.getBoundingClientRect();
    const dx = b.left + b.width / 2 - (a.left + a.width / 2);
    const dy = b.top + b.height / 2 - (a.top + a.height / 2);
    // How far ahead, and how far off to the side between the nearest edges.
    const ahead = dx * way[0] + dy * way[1];
    const aside = way[0] ? Math.max(0, b.top - a.bottom, a.top - b.bottom) : Math.max(0, b.left - a.right, a.left - b.right);
    if (ahead <= 1) continue;
    const cost = ahead + aside * 3;
    if (cost < least) [best, least] = [other, cost];
  }
  best?.focus();
  best?.scrollIntoView({ block: 'nearest' });
  return true;
}
