const files = import.meta.glob('../assets/blocks/*.png', { eager: true, query: '?url', import: 'default' });

export const BLOCKS = [
  'grass', 'dirt', 'stone', 'cobble', 'planks', 'log', 'crafting', 'furnace', 'chest', 'diamond_ore',
  'gold_ore', 'iron_ore', 'coal_ore', 'redstone_ore', 'bookshelf', 'obsidian', 'bedrock', 'netherrack',
  'end_stone', 'diamond_block',
];

const urls = Object.fromEntries(
  Object.entries(files).map(([path, url]) => [path.slice(path.lastIndexOf('/') + 1, -4), url]),
);

export const blockUrl = (name) => urls[name] ?? urls.grass;
