(() => {
  // Lets the person point at something in the page and say what should change. The app turns it on. Then the page
  // gets no clicks, and the app hears what is under them. Runs before the page, so the page can't get in between.
  const app = parent
  const MOST = 6
  let on = false
  let over = null
  let picked = []
  let down = null
  let cover = null
  let cursor = null

  const small = (el) => {
    const { width, height } = el.getBoundingClientRect()
    return width < 64 && height < 64
  }
  /** What the person means: a button rather than the word in it, and an icon rather than one of its lines. */
  const meant = (e) => {
    const el = e.composedPath()[0]
    if (!(el instanceof Element)) return null
    const whole = el.closest('button, a, label, select, summary')
    if (whole) return whole
    const drawing = el.closest('svg')
    if (drawing && small(drawing)) return drawing
    return el === document.documentElement ? document.body : el
  }

  const LONG = 1200
  const wordsOf = (el) => {
    const own = el.innerText ?? el.textContent
    const said = own?.trim() ? own : el.placeholder || el.alt || el.getAttribute('aria-label') || el.title || (/^(?:button|submit)$/.test(el.type) && el.value) || ''
    return said.replace(/\s+/g, ' ').trim().slice(0, 200)
  }
  const htmlOf = (el) => {
    const all = el.outerHTML.replace(/(="[^"]{200})[^"]+"/g, '$1…"')
    return all.length > LONG ? `${all.slice(0, LONG)}…` : all
  }
  /** Where in a picture that a script draws, counted the way the script does. */
  const placeOf = (el, x, y) => {
    if (el.localName !== 'canvas') return null
    const r = el.getBoundingClientRect()
    return [((x - r.left) / r.width) * el.width, ((y - r.top) / r.height) * el.height, el.width, el.height].map(Math.round)
  }
  const tell = () => app.postMessage({ creation: { point: picked.map((p) => p.about) } }, '*')

  const draw = () => {
    if (!on) return
    const all = [...picked.map((p) => [p.el, true]), ...(over && !picked.some((p) => p.el === over) ? [[over, false]] : [])].filter(([el]) => el.isConnected)
    while (cover.childElementCount < all.length) cover.append(document.createElement('i'))
    ;[...cover.children].forEach((box, n) => {
      const [el, fixed] = all[n] ?? []
      if (!el) return void (box.style.display = 'none')
      const r = el.getBoundingClientRect()
      box.style.cssText = `position:fixed;box-sizing:border-box;border-radius:6px;pointer-events:none;left:${Math.max(1, r.left - 4)}px;top:${Math.max(1, r.top - 4)}px;width:${Math.min(innerWidth - 2, r.width + 8)}px;height:${Math.min(innerHeight - 2, r.height + 8)}px;border:2px ${fixed ? 'solid' : 'dashed'} #f55529;box-shadow:0 0 0 1px #fff,inset 0 0 0 1px #fff`
    })
    requestAnimationFrame(draw)
  }
  const begin = () => {
    const host = document.createElement('div')
    host.style.cssText = 'all:initial;position:fixed;inset:0;pointer-events:none;z-index:2147483647'
    cover = document.createElement('div')
    host.attachShadow({ mode: 'closed' }).append(cover)
    cursor = document.createElement('style')
    cursor.textContent = '*{cursor:crosshair!important}'
    document.documentElement.append(host, cursor)
    cover.host = host
    on = true
    draw()
  }
  const end = () => {
    on = false
    over = null
    picked = []
    cover?.host.remove()
    cursor?.remove()
  }

  const pick = (e) => {
    const el = meant(e)
    if (!el) return
    const about = { tag: el.localName, words: wordsOf(el), html: htmlOf(el), at: placeOf(el, e.clientX, e.clientY) }
    const more = e.ctrlKey || e.metaKey || e.shiftKey
    const known = picked.some((p) => p.el === el) && !about.at
    if (known) picked = picked.filter((p) => p.el !== el)
    else picked = [...(more ? picked : []), { el, about }].slice(-MOST)
    tell()
  }

  // buttons that are turned off hear no clicks, so this goes by the pointer
  const hears = {
    pointermove: (e) => (over = meant(e)),
    pointerleave: () => (over = null),
    pointerdown: (e) => (down = e.button ? null : [e.clientX, e.clientY]),
    pointerup: (e) => {
      if (down && Math.hypot(e.clientX - down[0], e.clientY - down[1]) < 12) pick(e)
      down = null
    },
    pointercancel: () => (down = null),
  }
  const STILL = ['click', 'dblclick', 'auxclick', 'contextmenu', 'mousedown', 'mouseup', 'mousemove', 'touchstart', 'touchmove', 'touchend', 'dragstart', 'submit']
  for (const name of [...Object.keys(hears), ...STILL])
    addEventListener(name, (e) => {
      if (!on) return
      hears[name]?.(e)
      e.stopImmediatePropagation()
      // a finger still scrolls
      if (!name.startsWith('touch')) e.preventDefault()
    }, { capture: true, passive: false })
  addEventListener('keydown', (e) => {
    if (!on || e.key !== 'Escape') return
    e.stopImmediatePropagation()
    app.postMessage({ creation: { point: null } }, '*')
  }, true)

  addEventListener('message', (e) => {
    const said = e.source === app && e.data?.prometheus
    if (!said) return
    e.stopImmediatePropagation()
    if (said.pointing === true && !on) begin()
    if (said.pointing === false && on) end()
    if (typeof said.without === 'number') {
      picked = picked.filter((_, n) => n !== said.without)
      tell()
    }
  }, true)
})()
