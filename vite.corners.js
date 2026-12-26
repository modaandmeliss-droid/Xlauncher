const corner = /^(border(-[a-z]+)*-radius|--r-(lg|md|sm))$/;

export default {
  postcssPlugin: 'corners',
  Declaration(decl) {
    if (!corner.test(decl.prop) || decl.value.includes('--round')) return;
    decl.value = decl.value.replace(/\b(\d+)px\b/g, (_, size) =>
      size === '999' ? 'min(999px, calc(18px * var(--round, 1)))' : `calc(${size}px * var(--round, 1))`,
    );
  },
};
