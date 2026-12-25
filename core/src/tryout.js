// Presses what there is to press, as somebody would who wants to know whether the page works. Only when the app asks
// for it, see src/panel/tryOut.ts. What goes wrong is told by preview.js, like always.
(() => {
  const app = parent
  const MOST = 25
  const KEYS = [['Enter', 'Enter', 13], [' ', 'Space', 32], ['ArrowLeft', 'ArrowLeft', 37], ['ArrowUp', 'ArrowUp', 38], ['ArrowRight', 'ArrowRight', 39], ['ArrowDown', 'ArrowDown', 40], ['w', 'KeyW', 87], ['a', 'KeyA', 65], ['s', 'KeyS', 83], ['d', 'KeyD', 68]]
  const all = (what) => [...document.querySelectorAll(what)].slice(0, MOST)

  function press() {
    for (const f of all('input:not([type]), input[type=text], input[type=search], input[type=number], textarea')) {
      if (f.value || f.readOnly || f.disabled) continue
      f.value = f.type === 'number' ? '3' : 'Test'
      for (const name of ['input', 'change']) f.dispatchEvent(new Event(name, { bubbles: true }))
    }
    for (const b of all('button, input[type=button], input[type=submit], input[type=checkbox], input[type=radio], summary, [onclick], [role=button], a[href^="#"]')) if (b.isConnected) b.click?.()
    for (const c of all('canvas')) {
      const at = c.getBoundingClientRect()
      const where = { clientX: at.x + at.width / 2, clientY: at.y + at.height / 2, bubbles: true, cancelable: true }
      for (const name of ['pointerdown', 'mousedown', 'pointermove', 'mousemove', 'pointerup', 'mouseup', 'click']) c.dispatchEvent(new (name.startsWith('pointer') ? PointerEvent : MouseEvent)(name, where))
    }
    const to = document.activeElement ?? document.body ?? document
    for (const [key, code, keyCode] of KEYS) for (const name of ['keydown', 'keyup']) to.dispatchEvent(new KeyboardEvent(name, { key, code, keyCode, which: keyCode, bubbles: true, cancelable: true }))
  }

  // a window that is not in view draws nothing, and then an empty drawing means nothing
  let frames = 0
  const count = () => void (++frames < 10 && requestAnimationFrame(count))

  /** Nothing at all is there, or every drawing is empty. */
  function empty() {
    const body = document.body
    if (!body || (!body.innerText.trim() && !body.querySelector('canvas, svg, img, video, input, button, select, textarea'))) return true
    const drawings = all('canvas').filter((c) => c.width && c.height)
    if (frames < 10 || !drawings.length || body.innerText.trim().length > 200) return false
    return drawings.every((c) => {
      // null for one that draws in another way, which can't be looked at from here
      if (!c.getContext('2d')) return false
      return c.toDataURL() === Object.assign(document.createElement('canvas'), { width: c.width, height: c.height }).toDataURL()
    })
  }

  addEventListener('message', (e) => {
    const said = e.source === app && e.data?.prometheus
    if (said?.press === true) {
      if (!frames) count()
      try { press() } finally { app.postMessage({ creation: { pressed: true } }, '*') }
    }
    if (said?.look === true) {
      let nothing = false
      try { nothing = empty() } finally { app.postMessage({ creation: { pressed: true, empty: nothing } }, '*') }
    }
  }, true)
})()
