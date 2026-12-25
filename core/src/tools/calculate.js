(() => {
  const MOST = 100_000
  const said = []
  let size = 0
  const words = (v) => {
    if (typeof v === 'string') return v
    if (v instanceof Set || v instanceof Map) return words([...v])
    const read = (_, x) => (typeof x === 'bigint' ? String(x) : x)
    return (typeof v === 'object' && v !== null && !(v instanceof Error) && JSON.stringify(v, read)) || String(v)
  }
  const print = (...all) => {
    const line = all.map(words).join(' ')
    size += line.length
    if (size < MOST) said.push(line)
  }
  globalThis.print = print
  globalThis.console = { log: print, info: print, warn: print, error: print, debug: print, table: print }
  Object.defineProperty(globalThis, '__said', { value: (last) => (said.length || last === undefined ? said.join('\n') : words(last)) })
  // these give a wrong date instead of the name that was asked for, because no languages are built in
  for (const name of ['toLocaleString', 'toLocaleDateString', 'toLocaleTimeString']) {
    Date.prototype[name] = () => {
      throw new Error(`${name} does not work here. Use getDay() (0 is Sunday), getDate(), getMonth() and getFullYear().`)
    }
  }
})()
