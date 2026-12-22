<script>
  import steve from '../assets/steve.png';

  let { src = null, size = 28 } = $props();
  let layers = $state(null);

  const names = ['front', 'back', 'right', 'left', 'top', 'bottom'];
  const regions = {
    front: [8, 8, 40, 8],
    back: [24, 8, 56, 8],
    right: [16, 8, 48, 8],
    left: [0, 8, 32, 8],
    top: [8, 0, 40, 0],
    bottom: [16, 0, 48, 0],
  };

  function cut(img, x, y) {
    const canvas = document.createElement('canvas');
    canvas.width = 8;
    canvas.height = 8;
    canvas.getContext('2d').drawImage(img, x, y, 8, 8, 0, 0, 8, 8);
    return canvas.toDataURL();
  }

  $effect(() => {
    const url = src ?? steve;
    let stale = false;
    const img = new Image();
    img.onload = () => {
      if (stale) return;
      const next = { base: {}, hat: {} };
      for (const name of names) {
        const [bx, by, hx, hy] = regions[name];
        next.base[name] = cut(img, bx, by);
        next.hat[name] = cut(img, hx, hy);
      }
      layers = next;
    };
    img.src = url;
    return () => {
      stale = true;
    };
  });
</script>

<span class="scene" style:--s="{size}px" aria-hidden="true">
  {#if layers}
    <span class="cube">
      {#each names as name}
        <i class="face {name}" style:background-image="url({layers.base[name]})"></i>
      {/each}
      {#each names as name}
        <i class="face hat {name}" style:background-image="url({layers.hat[name]})"></i>
      {/each}
    </span>
  {/if}
</span>

<style>
  .scene {
    display: inline-grid;
    place-items: center;
    width: calc(var(--s) * 1.7);
    height: calc(var(--s) * 1.7);
    perspective: calc(var(--s) * 9);
    flex: none;
  }
  .cube {
    position: relative;
    width: var(--s);
    height: var(--s);
    transform-style: preserve-3d;
    transform: rotateX(-20deg) rotateY(34deg);
  }
  .face {
    position: absolute;
    inset: 0;
    background-size: 100% 100%;
    image-rendering: pixelated;
    backface-visibility: hidden;
    --d: calc(var(--s) * 0.5);
  }
  .hat {
    inset: calc(var(--s) * -0.0625);
    --d: calc(var(--s) * 0.5625);
  }
  .front { transform: translateZ(var(--d)); }
  .back { transform: rotateY(180deg) translateZ(var(--d)); }
  .right { transform: rotateY(90deg) translateZ(var(--d)); }
  .left { transform: rotateY(-90deg) translateZ(var(--d)); }
  .top { transform: rotateX(90deg) translateZ(var(--d)); }
  .bottom { transform: rotateX(-90deg) translateZ(var(--d)); }
</style>
