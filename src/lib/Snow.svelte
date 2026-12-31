<script>
  import { onMount } from 'svelte';
  import { snow } from './snow-setting.svelte.js';
  import { createPile, drag, grab, isWinter, land, tracePile } from './snow.js';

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
    let held = null;

    const random = (min, max) => min + Math.random() * (max - min);
    const flake = (y) => ({ x: random(0, innerWidth), y, vx: random(-8, 8), vy: random(25, 55), r: random(1, 2.6) });

    function onmove(e) {
      if (mouse) moved += e.clientX - mouse.x;
      mouse = { x: e.clientX, y: e.clientY };
    }

    function onleave() {
      mouse = null;
    }

    function release(left, top) {
      const { ball } = held;
      held = null;
      const vx = Math.max(-320, Math.min(320, ball.vx));
      falling.push({ x: left + ball.x, y: top - ball.radius, vx, vy: -60, r: ball.radius, limit: top + 80 });
    }

    function play(buttons, dt) {
      if (held) {
        const b = buttons.find((item) => item.pile === held.pile);
        if (!b) {
          held = null;
          return;
        }
        held.left = b.left;
        held.top = b.top;
        const x = mouse ? mouse.x - b.left : -1;
        const near = mouse && mouse.y >= b.top - 45 && mouse.y <= b.top + 20;
        if (near && x >= 0 && x < b.pile.depth.length) {
          drag(b.pile, held.ball, x, dt);
          return;
        }
        if (near) drag(b.pile, held.ball, Math.max(-1, Math.min(b.pile.depth.length, x)), dt);
        release(b.left, b.top);
        return;
      }
      if (!mouse || Math.abs(moved) < 2) return;
      for (const b of buttons) {
        const x = mouse.x - b.left;
        if (mouse.y < b.top - 16 || mouse.y > b.top + 8 || x < 0 || x >= b.pile.depth.length) continue;
        const ball = grab(b.pile, x);
        if (ball) {
          held = { pile: b.pile, ball, left: b.left, top: b.top };
          return;
        }
      }
    }

    function visibleButtons() {
      const found = [];
      for (const el of targets) {
        const box = el.getBoundingClientRect();
        if (box.width < 80 || box.height < 30) continue;
        const style = getComputedStyle(el);
        const side = el.closest('aside');
        if (!side && style.backgroundColor === 'rgba(0, 0, 0, 0)' && !parseFloat(style.borderTopWidth)) continue;
        const hit = document.elementFromPoint(box.left + box.width / 2, box.top + 3);
        if (!el.contains(hit)) continue;
        const inset = Math.min(8, parseFloat(style.borderTopLeftRadius) || 0) / 2;
        const width = Math.round(box.width - inset * 2);
        let pile = piles.get(el);
        if (pile?.depth.length !== width) {
          pile = createPile(width);
          piles.set(el, pile);
        }
        found.push({ pile, left: box.left + inset, top: box.top + 1, scale: side && box.height <= 46 ? 0.45 : 1 });
      }
      return found;
    }

    function dot(x, y, r) {
      ctx.moveTo(x + r, y);
      ctx.arc(x, y, r, 0, Math.PI * 2);
    }

    function drawPile({ pile, left, top, scale }) {
      const shade = ctx.createLinearGradient(0, top - 14, 0, top + 3);
      shade.addColorStop(0, '#ffffff');
      shade.addColorStop(1, '#d3ddec');
      ctx.fillStyle = shade;
      tracePile(ctx, pile, left, top, scale);
      ctx.fill();
    }

    function drawBall({ ball, left, top }) {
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
      if (now - last < 15) return;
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
          (b) => before < b.top && f.y >= b.top && f.x >= b.left && f.x < b.left + b.pile.depth.length && Math.random() < 0.65,
        );
        if (hit) land(hit.pile, f.x - hit.left, f.r * 6);
        if (hit || f.y > innerHeight) flakes[i] = flake(-4);
      }

      for (const b of buttons) {
        const size = b.pile.depth.length;
        if (Math.random() < (dt * size) / 25) land(b.pile, random(0, size), 5);
      }
      play(buttons, dt);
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
      ctx.fillStyle = '#eef2f8';
      if (held) drawBall(held);
      ctx.beginPath();
      for (const list of [flakes, falling, splinters]) {
        for (const p of list) dot(p.x, p.y, p.r);
      }
      ctx.fill();
    }

    addEventListener('pointermove', onmove, { passive: true });
    document.documentElement.addEventListener('pointerleave', onleave);
    frame = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(frame);
      removeEventListener('pointermove', onmove);
      document.documentElement.removeEventListener('pointerleave', onleave);
      ctx.clearRect(0, 0, canvas.width, canvas.height);
    };
  });
</script>

<canvas bind:this={canvas} aria-hidden="true"></canvas>

<style>
  canvas { position: fixed; inset: 0; width: 100%; height: 100%; pointer-events: none; z-index: 60; }
</style>
