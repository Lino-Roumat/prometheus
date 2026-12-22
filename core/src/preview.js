(() => {
  // nothing is saved: these forget everything when the page closes
  const memory = () => {
    const kept = new Map()
    return new Proxy({}, {
      get: (_, k) => ({
        getItem: (n) => kept.get(String(n)) ?? null,
        setItem: (n, v) => void kept.set(String(n), String(v)),
        removeItem: (n) => void kept.delete(String(n)),
        clear: () => kept.clear(),
        key: (i) => [...kept.keys()][i] ?? null,
        length: kept.size,
      })[k] ?? kept.get(String(k)),
      set: (_, k, v) => (kept.set(String(k), String(v)), true),
      deleteProperty: (_, k) => (kept.delete(String(k)), true),
      has: (_, k) => kept.has(String(k)),
      ownKeys: () => [...kept.keys()],
      getOwnPropertyDescriptor: (_, k) => (kept.has(String(k)) ? { value: kept.get(String(k)), configurable: true, enumerable: true, writable: true } : undefined),
    })
  }
  for (const name of ['localStorage', 'sessionStorage']) Object.defineProperty(window, name, { value: memory() })

  // a message from the page appears inside the page, not over the whole app
  window.alert = (words) => {
    const box = document.createElement('div')
    box.setAttribute('role', 'alert')
    box.textContent = String(words)
    box.style.cssText = 'position:fixed;left:50%;bottom:16px;transform:translateX(-50%);max-width:80%;z-index:2147483647;padding:10px 16px;border-radius:8px;background:#101012;color:#fff;font:14px/1.5 system-ui,sans-serif'
    document.documentElement.append(box)
    setTimeout(() => box.remove(), 4000)
  }

  // a link to somewhere else would only leave an error in place of the page
  addEventListener('click', (e) => {
    const link = e.target instanceof Element && e.target.closest('a[href]')
    if (link && !link.getAttribute('href').startsWith('#')) e.preventDefault()
  })
})()
