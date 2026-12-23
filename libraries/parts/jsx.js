// Turns JSX and TypeScript into what a browser understands, for pages that count on Babel for it and for
// components that came without a page.

import { transform } from 'sucrase'

const plain = (code) => transform(code, { transforms: ['jsx', 'typescript'], jsxRuntime: 'classic', production: true }).code
const load = (code) => import(URL.createObjectURL(new Blob([code], { type: 'text/javascript' })))

/** A component without `export default` still has a name: the last one is usually the one that holds the others. */
function shown(code) {
  if (/^\s*export\s+default\b|\bas\s+default\b/m.test(code) || /\b(?:createRoot|render)\s*\(/.test(code)) return code
  const last = [...code.matchAll(/^(?:export\s+)?(?:function|class|const|let|var)\s+([A-Z]\w*)/gm)].pop()?.[1]
  return last ? `${code}\nexport default ${last}` : code
}

async function run(script) {
  const code = script.textContent
  if (script.type === 'text/component') {
    const { default: What } = await load(plain(shown(code)))
    if (!What) return
    const place = document.body.appendChild(document.createElement('div'))
    ReactDOM.createRoot(place).render(typeof What === 'function' || What.$$typeof !== Symbol.for('react.transitional.element') ? React.createElement(What) : What)
    return
  }
  const ready = plain(code)
  if (/^\s*(?:import|export)\b/m.test(ready)) return load(ready)
  const next = document.createElement('script')
  // a name of its own, so that the line of a mistake is not taken for a line of the page
  next.textContent = `${ready}\n//# sourceURL=blob:script`
  document.body.append(next)
}

document.addEventListener('DOMContentLoaded', async () => {
  for (const script of document.querySelectorAll('script[type="text/component"], script[type="text/babel"], script[type="text/jsx"]')) {
    try {
      await run(script)
    } catch (e) {
      reportError(e)
    }
  }
})
