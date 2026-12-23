// Models write for the third version of Tailwind, which was set up with an object. The fourth is set up in CSS, so
// what is put in that object is written there too. The rest gives borders and buttons back their earlier look.
{
  const styles = document.createElement('style')
  styles.type = 'text/tailwindcss'
  const base = `@import "tailwindcss";
@custom-variant dark (&:where(.dark, .dark *));
@layer base {
  *, ::after, ::before, ::backdrop, ::file-selector-button { border-color: var(--color-gray-200, currentcolor); }
  button:not(:disabled), [role="button"]:not(:disabled) { cursor: pointer; }
}`
  const flat = (all, name) =>
    Object.entries(all ?? {}).flatMap(([key, value]) => {
      const at = key === 'DEFAULT' ? name : `${name}-${key}`
      if (Array.isArray(value)) return [[at, value.filter((v) => typeof v === 'string').join(', ')]]
      return value && typeof value === 'object' ? flat(value, at) : [[at, String(value)]]
    })
  const GROUPS = { colors: '--color', fontFamily: '--font', borderRadius: '--radius', boxShadow: '--shadow', spacing: '--spacing', animation: '--animate', screens: '--breakpoint' }
  const write = (config = {}) => {
    const theme = { ...config.theme, ...config.theme?.extend }
    const lines = Object.entries(GROUPS).flatMap(([group, name]) => flat({ ...config.theme?.[group], ...theme[group] }, name)).map(([name, value]) => `${name}: ${value};`)
    const frames = Object.entries(theme.keyframes ?? {}).map(([name, steps]) =>
      `@keyframes ${name} { ${Object.entries(steps).map(([at, rules]) => `${at} { ${Object.entries(rules).map(([k, v]) => `${k.replace(/[A-Z]/g, (l) => `-${l.toLowerCase()}`)}: ${v};`).join(' ')} }`).join(' ')} }`)
    const dark = config.darkMode === 'media' ? base.replace(/@custom-variant.*\n/, '') : base
    styles.textContent = `${dark}\n@theme { ${lines.join(' ')} ${frames.join(' ')} }`
  }
  let config = {}
  // not written as an object of its own, because a page may put another in its place
  Object.defineProperty(window, 'tailwind', {
    configurable: true,
    get: () => ({
      get config() { return config },
      set config(to) { write((config = to)) },
    }),
    set: (to) => write((config = to?.config ?? {})),
  })
  write()
  document.head.append(styles)
}
