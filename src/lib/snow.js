const MAX_DEPTH = 7;

export const isWinter = (date = new Date()) => [11, 0, 1].includes(date.getMonth());

export function createPile(width) {
  const pile = { depth: new Float32Array(Math.max(8, Math.round(width))), ball: null };
  pile.depth.forEach((_, i) => (pile.depth[i] = 1.5 * edge(pile, i)));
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

export function push(pile, x, dx) {
  if (pile.ball || !(pile.depth[Math.floor(x)] >= 1)) return;
  const direction = Math.sign(dx) || (x < pile.depth.length / 2 ? 1 : -1);
  const speed = Math.min(190, Math.max(75, Math.abs(dx) * 25));
  pile.ball = { x, volume: 3, radius: 1.7, angle: 0, speed: direction * speed };
}

export function roll(pile, dt) {
  const { ball, depth } = pile;
  if (!ball) return null;
  const front = ball.x + ball.speed * dt + Math.sign(ball.speed) * ball.radius;
  const from = Math.max(0, Math.floor(Math.min(ball.x, front)));
  const to = Math.min(depth.length - 1, Math.floor(Math.max(ball.x, front)));
  for (let i = from; i <= to; i++) {
    ball.volume += depth[i];
    depth[i] = 0;
  }
  ball.x += ball.speed * dt;
  ball.radius = Math.min(13, Math.sqrt(ball.volume * 0.7));
  ball.angle += (ball.speed * dt) / ball.radius;
  if (ball.x >= 0 && ball.x < depth.length) return null;
  pile.ball = null;
  return ball;
}
