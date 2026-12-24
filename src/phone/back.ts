// The back button of the phone. Each page and each thing opened over it is one step in the history of
// the browser, so going back closes what is on top first, then leads to the page before.

import { useEffect, useRef } from 'react'
import { get, goTo, openChat, openProject, watch, type View } from '../store'
import { newThread } from '../threads/state'
import { onPhone } from './on'

interface Spot {
  view: View
  id: string | null
  /** How many things are open over the page. */
  over: number
}

/** Closes what is open over the page, the newest last. */
const closers: (() => void)[] = []
/** Our own step back is on its way. */
let stepping = false
let leadingTo: Spot | null = null
/** Where the person was before the browser had to read this page again. */
let left: Spot | null = null

const spot = (): Spot => {
  const s = get()
  return { view: s.view, id: s.projectId ?? s.open?.chat.id ?? null, over: closers.length }
}
const same = (a: Spot, b: Spot) => a.view === b.view && a.id === b.id

let soon = 0
/** After everything that belongs to one tap: a menu may close and a page open together. */
function later() {
  clearTimeout(soon)
  soon = window.setTimeout(sync)
}

function step(by: number) {
  stepping = true
  history.go(by)
}

function sync() {
  if (stepping || leadingTo || !get().ready) return
  if (left) {
    const to = { ...left, over: 0 }
    left = null
    history.replaceState(to, '')
    return void lead(to)
  }
  const before = history.state as Spot | null
  const now = spot()
  if (!before) return history.replaceState(now, '')
  const moved = !same(before, now)
  // what was opened over the old page makes room for the new one
  if (moved && before.over) return before.over > 1 ? step(1 - before.over) : history.replaceState(now, '')
  if (before.over > now.over) return step(now.over - before.over)
  if (moved || now.over > before.over) history.pushState(now, '')
}

async function lead(to: Spot) {
  leadingTo = to
  if (to.view === 'chat') await openChat(to.id!)
  else if (to.view === 'project') openProject(to.id!)
  else if (to.view === 'home' && to.id) newThread(to.id)
  else goTo(to.view)
  leadingTo = null
  later()
}

export function watchBack() {
  left = history.state
  watch(later)
  window.addEventListener('popstate', (e) => {
    if (stepping) {
      stepping = false
      return later()
    }
    const to = e.state as Spot | null
    if (!to) return
    while (closers.length > to.over) closers.pop()!()
    if (!same(to, spot())) void lead(to)
  })
}

/** On a phone, the back button closes this as long as it is open. */
export function useBack(open: boolean, close: () => void) {
  const now = useRef(close)
  now.current = close
  useEffect(() => {
    if (!onPhone || !open) return
    const closer = () => now.current()
    closers.push(closer)
    later()
    return () => {
      const at = closers.indexOf(closer)
      if (at >= 0) closers.splice(at, 1)
      later()
    }
  }, [open])
}
