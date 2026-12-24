// The way to the PC when the screen runs on a phone. The other end is phone/src/door.rs.

import type { CoreEvent, Problem } from '../types'
import { app, tellApp } from './app'

const AWAY: Problem = { code: 'pc_away' }
const ONLY_THERE: Problem = { code: 'only_on_pc' }
/** How long the PC may be silent before the person is told. */
const PATIENCE = 4000
const SEEN = 'last-reached'

let tell: (e: CoreEvent) => void = () => {}

async function ask(path: string, body: object, signal?: AbortSignal): Promise<unknown> {
  let r: Response
  try {
    r = await fetch(path, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body), signal })
  } catch {
    throw AWAY
  }
  const said = await r.json().catch(() => null) as Problem | null
  if (r.ok) return said
  if (r.status === 401) {
    tell({ type: 'removed' })
    throw said ?? AWAY
  }
  // 400 is the core's own answer; anything else comes from the road, not from Prometheus
  throw r.status === 400 && said ? said : AWAY
}

const hello = () => ask('/api/hello', {}, AbortSignal.timeout(5000)).then(() => localStorage.setItem(SEEN, String(Date.now())))
export const lastReached = () => Number(localStorage.getItem(SEEN)) || null

/** Shows the code that was scanned, once. */
export const pair = (code: string, name: string) => ask('/api/pair', { code, name })
export const leave = () => ask('/api/leave', {})

// ---- news from the PC

let news: EventSource | null = null
let trying = false
let hiddenAt = 0

function open(): Promise<void> {
  news?.close()
  const now = (news = new EventSource('/api/events'))
  now.onmessage = (e) => tell(JSON.parse(e.data))
  return new Promise((ready, failed) => {
    now.onopen = () => ready()
    now.onerror = () => {
      failed(AWAY)
      // the browser would try again by itself, but could not tell what was missed
      if (news === now) void again()
    }
  })
}

/** Keeps trying until the PC answers, then has the screen read everything afresh. */
async function again() {
  if (trying) return
  trying = true
  news?.close()
  const late = setTimeout(() => tell({ type: 'away' }), PATIENCE)
  try {
    for (let wait = 500; ; wait = Math.min(wait * 1.6, 15_000)) {
      try {
        await hello()
        await open()
        break
      } catch (e) {
        if ((e as Problem).code === 'phone_unknown') return
        await pause(wait)
      }
    }
    tell({ type: 'back' })
  } finally {
    clearTimeout(late)
    trying = false
  }
}

let wake = () => {}
const pause = (ms: number) => new Promise<void>((done) => {
  const timer = setTimeout(done, ms)
  wake = () => { clearTimeout(timer); done() }
})
/** The person doesn't want to wait for the next try. */
export function now() {
  if (trying) wake()
  else void again()
}

function watch() {
  // a phone that slept has lost its connection, often without noticing
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) hiddenAt = Date.now()
    else if (hiddenAt && Date.now() - hiddenAt > 5000) now()
  })
  window.addEventListener('online', now)
}

// ---- what a phone does in its own way

/** Hands the person something to keep. */
function save(address: string, name = '') {
  const a = document.createElement('a')
  a.href = address
  a.download = name
  a.click()
}

const own: Record<string, (args: Record<string, string>) => unknown> = {
  open_link: ({ url }) => (app ? tellApp({ do: 'open', url: url! }) : void window.open(url, '_blank', 'noopener,noreferrer')),
  save_text: ({ name, text }) => {
    // inside an app nothing takes a file that a page made up
    if (app) return tellApp({ do: 'save', name: name!, text: text ?? '' }), true
    const address = URL.createObjectURL(new Blob([text ?? '']))
    save(address, name)
    setTimeout(() => URL.revokeObjectURL(address), 60_000)
    return true
  },
  // the browser shows how it goes, so there is no number of chats to report
  export: () => (save('/api/export'), null),
  open_file: ({ id, path }) => save(`/api/file?${new URLSearchParams({ id: id!, path: path! })}`),
  preview: ({ page }) => ask('/api/preview', { page }),
  programs: ({ turn }) => (turn === undefined ? ask('/api/programs', {}) : Promise.reject(ONLY_THERE)),
  start_again: () => location.reload(),
  // the window belongs to the phone
  ready: () => null, call_back: () => null, minimize: () => null, maximize: () => null, close: () => null,
}

export const door = {
  call: (name: string, args: object) => ask(`/api/call/${name}`, args),
  shell: async (name: string, args: object) => {
    const how = own[name]
    if (!how) throw ONLY_THERE
    return how(args as Record<string, string>)
  },
  listen: async (on: (e: CoreEvent) => void) => {
    tell = on
    watch()
    try {
      await hello()
      await open()
    } catch (e) {
      if ((e as Problem).code !== 'phone_unknown') void again()
      throw e
    }
  },
}
