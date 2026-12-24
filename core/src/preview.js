(() => {
  const app = parent
  /** The only words a page has for the app, see src/panel/PageView.tsx. */
  const tell = (what) => app.postMessage({ creation: what }, '*')

  // What a page keeps would be lost, because a sealed page has no place of its own. So the app keeps it.
  const MOST = 2_000_000
  const memory = (kept, changed) => {
    const size = () => [...kept].reduce((sum, [k, v]) => sum + k.length + v.length, 0)
    const put = (k, v) => {
      if (v !== null && size() - (kept.get(k)?.length ?? 0) + v.length > MOST) throw new DOMException('There is no more room to keep things.', 'QuotaExceededError')
      if (v === null) kept.delete(k)
      else kept.set(k, v)
      changed?.(k, v)
      return true
    }
    return new Proxy({}, {
      get: (_, k) => ({
        getItem: (n) => kept.get(String(n)) ?? null,
        setItem: (n, v) => void put(String(n), String(v)),
        removeItem: (n) => void put(String(n), null),
        clear: () => [...kept.keys()].forEach((n) => put(n, null)),
        key: (i) => [...kept.keys()][i] ?? null,
        length: kept.size,
      })[k] ?? kept.get(String(k)),
      set: (_, k, v) => put(String(k), String(v)),
      deleteProperty: (_, k) => put(String(k), null),
      has: (_, k) => kept.has(String(k)),
      ownKeys: () => [...kept.keys()],
      getOwnPropertyDescriptor: (_, k) => (kept.has(String(k)) ? { value: kept.get(String(k)), configurable: true, enumerable: true, writable: true } : undefined),
    })
  }
  const kept = new Map()
  let waiting = null
  const changed = (k, v) => {
    // all that is kept in one go is told in one go
    if (!waiting) {
      waiting = {}
      setTimeout(() => {
        tell({ keep: waiting })
        waiting = null
      })
    }
    waiting[k] = v
  }
  Object.defineProperty(window, 'localStorage', { value: memory(kept, changed) })
  Object.defineProperty(window, 'sessionStorage', { value: memory(new Map()) })

  // What goes wrong is told once, with the line it happened in, so the model can be asked to repair it.
  let firstLine = 0
  const said = new Set()
  const trouble = (words, line = 0, own = false) => {
    words = String(words).slice(0, 400)
    if (said.size > 4 || said.has(words) || /ResizeObserver loop|^Script error/.test(words)) return
    said.add(words)
    tell({ trouble: words, line: Math.max(0, line), own })
  }
  addEventListener('error', (e) => {
    if (!e.message) return
    // a script that was put together while the page runs counts its own lines
    const own = e.filename.startsWith('blob:')
    trouble(e.message, own ? e.lineno : e.lineno - firstLine, own)
  })
  addEventListener('unhandledrejection', (e) => trouble(e.reason?.message ?? e.reason))
  document.addEventListener('securitypolicyviolation', (e) => {
    if (/^(?:https?|wss?):/.test(e.blockedURI)) tell({ blocked: e.blockedURI.slice(0, 200) })
  })

  Object.defineProperty(window, '__prometheus', {
    value: {
      libraries: {},
      /** Called right before the page itself, with what it kept last time. */
      begin: (last) => {
        for (const [k, v] of Object.entries(last)) kept.set(k, v)
        firstLine = Number(/:(\d+):\d+\)?\s*$/.exec(new Error().stack.trim())?.[1] ?? 0) - 1
      },
    },
  })

  // a message from the page appears inside the page, not over the whole app
  window.alert = (words) => {
    const box = document.createElement('div')
    box.setAttribute('role', 'alert')
    box.textContent = String(words)
    box.style.cssText = 'position:fixed;left:50%;bottom:16px;transform:translateX(-50%);max-width:80%;z-index:2147483647;padding:10px 16px;border-radius:8px;background:#101012;color:#fff;font:14px/1.5 system-ui,sans-serif'
    document.documentElement.append(box)
    setTimeout(() => box.remove(), 4000)
  }
  // nothing can wait for an answer here, and a button that does nothing is worse than one that doesn't ask
  window.confirm = () => true
  window.prompt = () => {
    trouble('prompt() does not work here. Ask with a text box on the page instead.')
    return null
  }

  // a link to somewhere else would only leave an error in place of the page
  addEventListener('click', (e) => {
    const link = e.target instanceof Element && e.target.closest('a[href]')
    if (link && !link.getAttribute('href').startsWith('#')) e.preventDefault()
  })
})()
