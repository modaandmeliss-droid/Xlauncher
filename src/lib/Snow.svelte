<script>
  import { onMount } from 'svelte';
  import { snow } from './snow-setting.svelte.js';
  import { createPile, isWinter, land, push, roll } from './snow.js';

  let canvas = $state();
  let winter = $state(isWinter());
  const active = $derived(winter && snow.enabled && !matchMedia('(prefers-reduced-motion: reduce)').matches);

  onMount(() => {
    const timer = setInterval(() => (winter = isWinter()), 60_000);
    return () => clearInterval(timer);
  });

  $effect(() => {
    if (!active || !canvas) return;
    const ctx = canvas.getContext('2d');
    const piles = new WeakMap();
    const flakes = [];
    let falling = [];
    let splinters = [];
    let targets = [];
    let frame = 0;
    let last = performance.now();
    let scanned = 0;
    let mouse = null;
    let moved = 0;

    const random = (min, max) => min + Math.random() * (max - min);
    const flake = (y) => ({ x: random(0, innerWidth), y, vx: random(-8, 8), vy: random(25, 55), r: random(1, 2.6) });

    function onmove(e) {
      if (mouse) moved = e.clientX - mouse.x;
      mouse = { x: e.clientX, y: e.clientY };
    }

    function visibleButtons() {
      const found = [];
      for (const el of targets) {
        const box = el.getBoundingClientRect();
        if (box.width < 80 || box.height < 30) continue;
        const style = getComputedStyle(el);
        if (style.backgroundColor === 'rgba(0, 0, 0, 0)' && !parseFloat(style.borderTopWidth)) continue;
        const hit = document.elementFromPoint(box.left + box.width / 2, box.top + 3);
        if (!el.contains(hit)) continue;
        const inset = Math.min(8, parseFloat(style.borderTopLeftRadius) || 0) / 2;
        const width = Math.round(box.width - inset * 2);
        let pile = piles.get(el);
        if (pile?.depth.length !== width) {
          pile = createPile(width);
          piles.set(el, pile);
        }
        found.push({ pile, left: box.left + inset, top: box.top + 1 });
      }
      return found;
    }

    function dot(x, y, r) {
      ctx.moveTo(x + r, y);
      ctx.arc(x, y, r, 0, Math.PI * 2);
    }

    function drawPile({ pile, left, top }) {
      const { depth, ball } = pile;
      ctx.beginPath();
      ctx.moveTo(left, top);
      for (let i = 0; i < depth.length; i += 3) ctx.lineTo(left + i, top - depth[i]);
      ctx.lineTo(left + depth.length, top);
      ctx.fill();
      if (!ball) return;
      const x = left + ball.x;
      const y = top - ball.radius;
      ctx.beginPath();
      dot(x, y, ball.radius);
      ctx.fill();
      ctx.fillStyle = '#c9d2e0';
      ctx.beginPath();
      dot(x + Math.cos(ball.angle) * ball.radius * 0.5, y + Math.sin(ball.angle) * ball.radius * 0.5, ball.radius * 0.22);
      ctx.fill();
      ctx.fillStyle = '#eef2f8';
    }

    function tick(now) {
      frame = requestAnimationFrame(tick);
      if (now - last < 32) return;
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;

      if (now - scanned > 300) {
        scanned = now;
        targets = [...document.querySelectorAll('button')];
      }

      const ratio = devicePixelRatio;
      const width = Math.round(innerWidth * ratio);
      const height = Math.round(innerHeight * ratio);
      if (canvas.width !== width || canvas.height !== height) {
        canvas.width = width;
        canvas.height = height;
      }
      ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
      ctx.clearRect(0, 0, innerWidth, innerHeight);
      ctx.fillStyle = '#eef2f8';

      const buttons = visibleButtons();
      const wanted = Math.min(110, Math.round((innerWidth * innerHeight) / 7000));
      while (flakes.length < wanted) flakes.push(flake(random(0, innerHeight)));

      for (let i = 0; i < flakes.length; i++) {
        const f = flakes[i];
        const before = f.y;
        f.x += f.vx * dt;
        f.y += f.vy * dt;
        const hit = buttons.find(
          (b) => before < b.top && f.y >= b.top && f.x >= b.left && f.x < b.left + b.pile.depth.length && Math.random() < 0.4,
        );
        if (hit) land(hit.pile, f.x - hit.left, f.r * 3);
        if (hit || f.y > innerHeight) flakes[i] = flake(-4);
      }

      for (const b of buttons) {
        if (moved && mouse && mouse.y >= b.top - 12 && mouse.y <= b.top + 5) push(b.pile, mouse.x - b.left, moved);
        const ball = roll(b.pile, dt);
        if (ball) {
          falling.push({ x: b.left + ball.x, y: b.top - ball.radius, vx: ball.speed * 0.6, vy: 0, r: ball.radius, limit: b.top + 80 });
        }
      }
      moved = 0;

      falling = falling.filter((p) => {
        p.vy += 600 * dt;
        p.x += p.vx * dt;
        p.y += p.vy * dt;
        if (p.y < Math.min(p.limit, innerHeight - p.r)) return true;
        for (let i = 0; i < 8 + p.r; i++) {
          splinters.push({ x: p.x, y: p.y, vx: random(-90, 90), vy: random(-140, 0), r: random(1, 2.8), life: random(0.3, 0.7) });
        }
        return false;
      });
      splinters = splinters.filter((p) => {
        p.vy += 350 * dt;
        p.x += p.vx * dt;
        p.y += p.vy * dt;
        p.life -= dt;
        return p.life > 0;
      });

      buttons.forEach(drawPile);
      ctx.beginPath();
      for (const list of [flakes, falling, splinters]) {
        for (const p of list) dot(p.x, p.y, p.r);
      }
      ctx.fill();
    }

    addEventListener('pointermove', onmove, { passive: true });
    frame = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(frame);
      removeEventListener('pointermove', onmove);
      ctx.clearRect(0, 0, canvas.width, canvas.height);
    };
  });
</script>

<canvas bind:this={canvas} aria-hidden="true"></canvas>

<style>
  canvas { position: fixed; inset: 0; width: 100%; height: 100%; pointer-events: none; z-index: 60; }
</style>
