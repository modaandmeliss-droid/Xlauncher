<script>
  let { lines } = $props();

  const SLOTS = 60;
  const STEP = 10;
  const WIDTH = (SLOTS - 1) * STEP;

  const path = (values) =>
    [...Array(SLOTS - values.length).fill(0), ...values]
      .map((v, i) => `${i ? 'L' : 'M'}${i * STEP},${100 - (v ?? 0)}`)
      .join('');

  const drawn = $derived(
    lines.filter((l) => l.values.some((v) => v != null)).map((l) => ({ name: l.name, d: path(l.values) })),
  );
</script>

<div class="plot">
  <svg viewBox="0 0 {WIDTH} 100" preserveAspectRatio="none" aria-hidden="true">
    {#each drawn as { name, d } (name)}
      <path class="area {name}" d="{d}V100H0Z" />
      <path class="line {name}" {d} />
    {/each}
  </svg>
</div>

<style>
  .plot {
    justify-self: stretch;
    height: 200px;
    border: 1px solid #5f5f5f;
    background-color: #1a1a1a;
    background-image: linear-gradient(90deg, #2b2b2b 1px, transparent 1px), linear-gradient(#2b2b2b 1px, transparent 1px);
    background-size: 41px 28px;
  }
  svg { display: block; width: 100%; height: 100%; }
  .line { fill: none; stroke-width: 1.25; vector-effect: non-scaling-stroke; }
  .line.game { stroke: #eab308; }
  .line.launcher { stroke: #4c8dff; }
  .area.game { fill: rgba(234, 179, 8, 0.09); }
  .area.launcher { fill: rgba(30, 100, 255, 0.14); }
</style>
