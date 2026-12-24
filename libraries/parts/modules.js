// Lets a page import its libraries by the names and addresses it knows them by. Each becomes a small module that
// hands on what the library's own script already put in place.
// `wanted`: for each address, which library it is and the names the page takes from it.
__prometheus.link = (wanted) => {
  const imports = {}
  for (const [address, { is, names }] of Object.entries(wanted)) {
    const from = __prometheus.libraries[is]
    const missing = from[Symbol.for('missing')] ?? (() => undefined)
    const parts = {}
    for (const name of new Set([...Object.keys(from), ...names])) if (name !== 'default' && /^[\w$]+$/.test(name) && !/^\d/.test(name)) parts[name] = from[name] ?? missing(name)
    parts.default = from.default ?? from
    const at = `linked${Object.keys(imports).length}`
    __prometheus[at] = parts
    const lines = Object.keys(parts).map((name, n) => `const _${n}=m[${JSON.stringify(name)}];export{_${n} as ${name}}`)
    imports[address] = URL.createObjectURL(new Blob([`const m=__prometheus.${at};${lines.join(';')}`], { type: 'text/javascript' }))
  }
  const map = document.createElement('script')
  map.type = 'importmap'
  map.textContent = JSON.stringify({ imports })
  document.currentScript.after(map)
}
