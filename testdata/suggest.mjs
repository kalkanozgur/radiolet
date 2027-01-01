// Writes the expected answers in suggest.txt again after the rules in web/app/suggest.js were changed on purpose;
// the stations and the questions stay. Usage: node testdata/suggest.mjs
import { readFileSync, writeFileSync } from 'node:fs';
import { best, info, owners, plan, shownBefore } from '../web/app/suggest.js';

const file = new URL('suggest.txt', import.meta.url);
const split = (words, by = ',') => words.split(by).filter(Boolean);
const stations = [];
const out = [];
for (const line of readFileSync(file, 'utf8').trimEnd().split('\n')) {
  const [kind, ...rest] = line.split('\t');
  if (kind === 'plan' || kind === 'pick') continue;
  if (kind === 'owners') {
    const [name, url] = rest;
    out.push(['owners', name, url, owners({ name, url }).join(',')].join('\t'));
    continue;
  }
  out.push(line);
  if (kind === 'station') {
    const [name, url, country, tags, language, rate, clicks] = rest;
    stations.push({ station: { name, url }, info: info(country, tags), tags, language, rate: Number(rate), clicks: Number(clicks) });
  }
  if (kind !== 'case') continue;
  const [, home, on, mix, hand, recent, before] = rest;
  const shares = split(mix).map((s) => s.split('=')).map(([tag, share]) => [tag, Number(share)]);
  const chosen = split(hand);
  const wanted = plan(shares, { priority: chosen.length ? 'preferences' : 'smart', styles: chosen }, home, Number(on));
  const log = split(before, ' ').map((s) => ({ day: Number(s.slice(0, 5)), url: s.slice(6), minutes: 1 }));
  out.push(['plan', wanted.seeds.join(','), wanted.near, wanted.surprise].join('\t'));
  const found = best(stations, shares, [], home, { ...wanted, recent: split(recent, ' '), shown: shownBefore(log, Number(on)), chosen });
  for (const f of found) out.push(['pick', f.why, f.station.url].join('\t'));
}
writeFileSync(file, `${out.join('\n')}\n`);
