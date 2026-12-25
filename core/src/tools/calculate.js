(() => {
  const MOST = 100_000
  const said = []
  let size = 0
  const words = (v) => {
    if (typeof v === 'string') return v
    if (v instanceof Set || v instanceof Map) return words([...v])
    const read = (_, x) => (typeof x === 'bigint' ? String(x) : x)
    return (typeof v === 'object' && v !== null && !(v instanceof Error) && !(v instanceof Date) && JSON.stringify(v, read)) || String(v)
  }
  const print = (...all) => {
    const line = all.map(words).join(' ')
    size += line.length
    if (size < MOST) said.push(line)
  }
  globalThis.print = print
  globalThis.console = { log: print, info: print, warn: print, error: print, debug: print, table: print }
  Object.defineProperty(globalThis, '__said', { value: (last) => (said.length || last === undefined ? said.join('\n') : words(last)) })

  // Days without time zones: the 5th at midnight stays the 5th, also in what toISOString says. Everybody mixes these
  // up, models too, and in Paris the day would be the one before.
  const Real = Date
  const of = Real.prototype
  const away = of.getTimezoneOffset
  const read = Real.parse
  for (const what of ['FullYear', 'Month', 'Date', 'Day', 'Hours', 'Minutes', 'Seconds', 'Milliseconds']) for (const way of ['get', 'set']) if (of[`${way}UTC${what}`]) of[way + what] = of[`${way}UTC${what}`]
  of.getTimezoneOffset = () => 0
  Real.parse = (text) => [`${text}Z`, `${text} UTC`, text].map((t) => read(t)).find((t) => !isNaN(t)) ?? NaN
  const time = (all) => {
    if (all.length > 1) return Real.UTC(...all)
    if (!all.length) return Real.now() - away.call(new Real()) * 60_000
    return typeof all[0] === 'string' ? Real.parse(all[0]) : all[0]
  }
  globalThis.Date = new Proxy(Real, { construct: (_, all, as) => Reflect.construct(Real, [time(all)], as), apply: () => String(new Date()) })
  of.constructor = Date

  // no languages are built in, so names are always in English
  const DAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday']
  const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December']
  const name = (all, n, how) => (how === 'long' ? all[n] : all[n].slice(0, 3))
  const day = (d, how) => {
    const { weekday, year, month, day } = how && (how.weekday || how.year || how.month || how.day) ? how : { year: 1, month: 1, day: 1 }
    const named = month === 'long' || month === 'short'
    const date = named
      ? [[name(MONTHS, d.getMonth(), month), day && d.getDate()].filter(Boolean).join(' '), year && d.getFullYear()].filter(Boolean).join(day ? ', ' : ' ')
      : [year && d.getFullYear(), month && d.getMonth() + 1, day && d.getDate()].filter(Boolean).map((n) => String(n).padStart(2, '0')).join('-')
    return [weekday && name(DAYS, d.getDay(), weekday), date].filter(Boolean).join(', ')
  }
  const clock = (d) => d.toISOString().slice(11, 19)
  const all = { weekday: 'long', year: 1, month: 'long', day: 1 }
  const ways = {
    toString: (d) => `${day(d, all)}, ${clock(d)}`,
    toDateString: (d) => day(d, all),
    toTimeString: clock,
    toLocaleString: (d, how) => (how ? day(d, how) : `${day(d)}, ${clock(d)}`),
    toLocaleDateString: day,
    toLocaleTimeString: clock,
  }
  for (const [way, say] of Object.entries(ways)) of[way] = function (_, how) { return isNaN(this) ? 'Invalid Date' : say(this, how) }
})()
