<script>
  let { name, size = 20, solid = false } = $props();

  const paths = {
    back: 'M19 12H5m6-6l-6 6 6 6',
    refresh: 'M20 12a8 8 0 1 1-2.4-5.7M20 4v5h-5',
    home: 'M4 11l8-7 8 7M6 10v10h12V10',
    pencil: 'M4 20h4L19 9l-4-4L4 16z',
    close: 'M6 6l12 12M18 6L6 18',
    min: 'M5 12h14',
    max: 'M5 5h14v14H5z',
    search: 'M11 5a6 6 0 100 12 6 6 0 000-12zM20 20l-4.2-4.2',
    trash: 'M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13',
    folder: 'M3 7h6l2 2h10v10H3z',
    plus: 'M12 5v14M5 12h14',
    check: 'M5 12l5 5 9-10',
    bolt: 'M13 2L5 14h6l-1 8 8-12h-6z',
    download: 'M12 4v11m0 0l-4-4m4 4l4-4M5 20h14',
    chevron: 'M9 6l6 6-6 6',
    puzzle: 'M10 4a2 2 0 114 0v2h4v4h-2a2 2 0 100 4h2v4h-4v-2a2 2 0 10-4 0v2H6v-4h2a2 2 0 100-4H6V6h4z',
    gear: 'M12 9a3 3 0 100 6 3 3 0 000-6zM19 12l2-1-1-3-2 .5a7 7 0 00-1.5-1.5L17 5l-3-1-1 2a7 7 0 00-2 0L10 4 7 5l.5 2A7 7 0 006 8.5L4 8 3 11l2 1a7 7 0 000 2l-2 1 1 3 2-.5A7 7 0 007.5 19L7 21l3 1 1-2a7 7 0 002 0l1 2 3-1-.5-2a7 7 0 001.5-1.5l2 .5 1-3-2-1a7 7 0 000-2z',
    archive: 'M4 5h16v4H4zM5 9v10h14V9M10 13h4',
    dots: 'M12 5v.01M12 12v.01M12 19v.01',
  };

  const filled = {
    gear: 'M19.4 13c0-.3.1-.6.1-1s0-.7-.1-1l2.1-1.6c.2-.2.2-.4.1-.6l-2-3.5c-.1-.2-.4-.3-.6-.2l-2.5 1c-.5-.4-1.1-.7-1.7-1l-.4-2.6c0-.3-.2-.5-.5-.5h-4c-.3 0-.5.2-.5.4l-.4 2.7c-.6.2-1.1.6-1.7 1l-2.5-1c-.2-.1-.5 0-.6.2l-2 3.5c-.1.2-.1.5.1.6L4.6 11c0 .3-.1.6-.1 1s0 .7.1 1l-2.1 1.6c-.2.2-.2.4-.1.6l2 3.5c.1.2.4.3.6.2l2.5-1c.5.4 1.1.7 1.7 1l.4 2.6c0 .2.2.4.5.4h4c.3 0 .5-.2.5-.4l.4-2.6c.6-.3 1.2-.6 1.7-1l2.5 1c.2.1.5 0 .6-.2l2-3.5c.1-.2.1-.5-.1-.6zM12 15.5a3.5 3.5 0 110-7 3.5 3.5 0 010 7z',
    archive: 'M3 4h18v4H3zM4 9h16v11H4zM9 11v2.5h6V11z',
    puzzle: paths.puzzle,
    bolt: paths.bolt,
  };
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  {#if solid && filled[name]}
    <path d={filled[name]} fill="currentColor" fill-rule="evenodd" stroke="none" />
  {:else if name === 'play'}
    <path d="M7 4l13 8-13 8z" fill="currentColor" stroke="none" />
  {:else if name === 'stop'}
    <rect x="6" y="6" width="12" height="12" rx="2" fill="currentColor" stroke="none" />
  {:else}
    <path d={paths[name]} />
  {/if}
</svg>
