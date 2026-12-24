const MAX_DEPTH = 12;

export const isWinter = (date = new Date()) => [11, 0, 1].includes(date.getMonth());

export function createPile(width) {
  const pile = { depth: new Float32Array(Math.max(8, Math.round(width))), ball: null };
  pile.depth.forEach((_, i) => (pile.depth[i] = 4 * edge(pile, i)));
  return pile;
}

const edge = (pile, i) => Math.min(1, Math.sqrt((Math.min(i, pile.depth.length - 1 - i) + 1) / 8));

export function land(pile, x, amount) {
  const column = Math.floor(x);
  for (let offset = -5; offset <= 5; offset++) {
    const i = column + offset;
    if (i < 0 || i >= pile.depth.length) continue;
    const share = (amount * (6 - Math.abs(offset))) / 18;
    pile.depth[i] = Math.min(MAX_DEPTH * edge(pile, i), pile.depth[i] + share);
  }
}

export function grab(pile, x) {
  if (!(pile.depth[Math.floor(x)] >= 1)) return null;
  return { x, vx: 0, volume: 4, radius: 3, angle: 0 };
}

export function drag(pile, ball, x, dt) {
  const step = x - ball.x;
  ball.vx += (step / dt - ball.vx) * 0.4;
  if (!step) return;
  const front = x + Math.sign(step) * ball.radius;
  const from = Math.max(0, Math.floor(Math.min(ball.x, front)));
  const to = Math.min(pile.depth.length - 1, Math.floor(Math.max(ball.x, front)));
  for (let i = from; i <= to; i++) {
    ball.volume += pile.depth[i] * 0.6;
    pile.depth[i] = Math.min(pile.depth[i], 0.6);
  }
  ball.x = x;
  ball.radius = Math.min(16, Math.max(3, Math.sqrt(ball.volume * 0.4)));
  ball.angle += step / ball.radius;
}
