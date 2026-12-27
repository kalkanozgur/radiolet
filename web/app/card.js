// What is shared as a picture, the way a chat shows a link: the words of a link stand behind its "#"
// and reach no server (ADR-0010). The same card as ShareCard.kt and card.rs.
const WIDTH = 800;
const HEIGHT = 420;

/** The words on at most `most` lines that `fits` lets through; what is too much ends in "…". */
export function wrapped(text, most, fits) {
  const words = text.trim().split(/\s+/);
  const lines = [];
  while (words.length && lines.length < most) {
    let count = 1;
    while (count < words.length && fits(words.slice(0, count + 1).join(' '))) count++;
    lines.push(words.splice(0, count).join(' '));
  }
  return lines.map((line, i) => {
    let shown = words.length && i === lines.length - 1 ? `${line}…` : line;
    const letters = [...line];
    while (!fits(shown) && letters.length > 1) {
      letters.pop();
      shown = `${letters.join('').trimEnd()}…`;
    }
    return shown;
  });
}

/** Null when it cannot be reached, or when its server keeps it from being drawn on. */
const load = (address) => new Promise((done) => {
  const image = new Image();
  image.crossOrigin = 'anonymous';
  image.onload = () => done(image);
  image.onerror = () => done(null);
  image.src = address;
});

function paint(canvas, { song, station }, picture) {
  const at = canvas.getContext('2d');
  // The canvas itself tells the colours of the theme.
  const color = (name) => {
    canvas.style.color = `var(--${name})`;
    return getComputedStyle(canvas).color;
  };
  const box = (name, x, width) => {
    at.fillStyle = color(name);
    at.fillRect(x, 0, width, HEIGHT);
  };
  canvas.width = WIDTH;
  canvas.height = HEIGHT;
  box('bar', 0, WIDTH);
  box('raised', 0, HEIGHT);
  const { fontFamily } = getComputedStyle(canvas);
  if (picture) {
    // A vector may have no size of its own.
    const [width, height] = [picture.naturalWidth || HEIGHT, picture.naturalHeight || HEIGHT];
    const scale = HEIGHT / Math.max(width, height);
    at.drawImage(picture, (HEIGHT - width * scale) / 2, (HEIGHT - height * scale) / 2, width * scale, height * scale);
  } else {
    at.font = `200px ${fontFamily}`;
    at.fillStyle = color('accent');
    at.textAlign = 'center';
    at.fillText([...station][0]?.toUpperCase() ?? '', HEIGHT / 2, HEIGHT / 2 + 70);
  }
  at.textAlign = 'left';
  at.textBaseline = 'top';
  let y = 36;
  const write = (text, size, name, weight, most) => {
    at.font = `${weight} ${size}px ${fontFamily}`;
    at.fillStyle = color(name);
    for (const line of wrapped(text, most, (words) => at.measureText(words).width <= WIDTH - HEIGHT - 56)) {
      at.fillText(line, HEIGHT + 28, y);
      y += size * 1.2;
    }
    y += 10;
  };
  // "Artist - Title", as the stations send it.
  const [artist, ...title] = song ? song.split(' - ') : [station];
  write(title.join(' - ') || artist, 40, 'text', 700, 3);
  if (title.length) write(artist, 32, 'muted', 400, 2);
  if (song && station) write(station, 28, 'accent', 700, 1);
  y = HEIGHT - 52;
  write('RadioLet', 24, 'muted', 400, 1);
}

/** Paints the card, at once without a picture and again with the first of `pictures` that comes; `wanted` tells whether it still matters. */
export async function drawCard(canvas, names, pictures, wanted) {
  paint(canvas, names, null);
  for (const address of pictures.filter(Boolean)) {
    const picture = await load(address);
    if (!wanted()) return;
    if (picture) return paint(canvas, names, picture);
  }
}
