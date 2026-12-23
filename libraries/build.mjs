// Puts together the libraries that creations may count on, see src/panel/libraries.ts. A sealed page can't fetch
// them, so they come with the app, one file each. Runs before the interface is built.

import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { rolldown } from 'rolldown'

const OUT = 'public/libraries'
const read = (file) => readFileSync(`node_modules/${file}`, 'utf8')
const part = (name) => readFileSync(`libraries/parts/${name}.js`, 'utf8')

/** Parts that need React take the one the page already has. */
const given = {
  name: 'given',
  resolveId: (id) => (/^react(-dom)?(\/|$)/.test(id) ? `\0${id}` : null),
  load: (id) => (id[0] === '\0' && id.startsWith('\0react') ? `module.exports = __prometheus.libraries[${JSON.stringify(id.slice(1))}]` : null),
}

async function together(name) {
  const bundle = await rolldown({
    input: `libraries/parts/${name}.js`,
    platform: 'browser',
    plugins: name === 'react' ? [] : [given],
    transform: { define: { 'process.env.NODE_ENV': '"production"' } },
    logLevel: 'warn',
    onLog: (level, log, tell) => log.code !== 'MODULE_LEVEL_DIRECTIVE' && tell(level, log),
  })
  const { output } = await bundle.generate({ format: 'iife', minify: true, comments: { legal: true, annotation: false, jsdoc: false } })
  await bundle.close()
  return output[0].code
}

/** The styles and the drawings of Font Awesome, as one script. */
function fontAwesome() {
  const fonts = { solid: 'fa-solid-900', regular: 'fa-regular-400', brands: 'fa-brands-400' }
  const at = '@fortawesome/fontawesome-free'
  const face = (family, weight, file) =>
    `@font-face{font-family:"${family}";font-weight:${weight};src:url(data:font/woff2;base64,${readFileSync(`node_modules/${at}/webfonts/${file}.woff2`).toString('base64')})}`
  const styles = read(`${at}/css/all.min.css`).replace(/@font-face\s*\{[^}]*\}/g, '')
  const [version] = /\d+(?= Free)/.exec(styles)
  const css = styles + face(`Font Awesome ${version} Free`, 900, fonts.solid) + face(`Font Awesome ${version} Free`, 400, fonts.regular) + face(`Font Awesome ${version} Brands`, 400, fonts.brands)
  return `{const s=document.createElement('style');s.textContent=${JSON.stringify(css)};document.head.append(s)}`
}

const all = {
  modules: () => part('modules'),
  diagram: () => part('diagram'),
  tailwind: () => part('tailwind') + read('@tailwindcss/browser/dist/index.global.js'),
  mermaid: () => `${read('mermaid/dist/mermaid.min.js')};__prometheus.libraries.mermaid={default:window.mermaid}`,
  fontawesome: fontAwesome,
}
for (const name of ['react', 'jsx', 'recharts', 'lucide-react', 'lucide', 'three', 'chart', 'd3', 'marked']) all[name] = () => together(name)

rmSync(OUT, { recursive: true, force: true })
mkdirSync(OUT, { recursive: true })
for (const [name, make] of Object.entries(all)) {
  // each goes inside a <script>, which these two would end or confuse
  const code = (await make()).replace(/<\/(?=script)/gi, '<\\/').replace(/<!--/g, '<\\!--')
  new Function(code)
  writeFileSync(`${OUT}/${name}.js`, code)
  console.log(`${name.padEnd(14)}${Math.round(code.length / 1024)} KB`)
}
