// Opens the pages of an answer where nobody sees them, presses their buttons and keys, and says what went wrong. Max
// asks for it, because a model can't see from reading whether a page works. See core/src/chat/max/open.rs.

import { useEffect } from 'react'
import { openers } from '../ears'
import { call, shell } from '../host'
import { onPhone } from '../phone/on'
import { text } from '../text'
import type { Message, OpenChat, TryOut } from '../types'
import { findItems } from './items'
import { wholePage, withKept, type Page } from './page'

const t = text.tryOut
/** What one answer opens at most, and how many troubles of each are told. */
const PAGES = 3
const TROUBLES = 4
/** Long enough for its first pictures, and for what a button begins. */
const PAUSE = 1200
/** A page that says nothing for this long is caught in a loop. */
const STUCK = 12_000

/** What only fails because nobody really clicked. */
const ONLY_HERE = /user (?:gesture|activation|didn.t interact)|play\(\) failed|pointer ?lock|fullscreen|permissions policy|clipboard/i

const wait = (ms: number) => new Promise((go) => setTimeout(go, ms))

async function openPage(page: Page): Promise<string[]> {
  const frame = document.createElement('iframe')
  const trouble = new Set<string>()
  let hear: (said: { pressed?: unknown; empty?: unknown }) => void = () => {}
  const listen = (e: MessageEvent) => {
    const said = e.source === frame.contentWindow && (e.data as { creation?: Record<string, unknown> } | null)?.creation
    if (!said || typeof said !== 'object') return
    if (typeof said.trouble === 'string' && trouble.size < TROUBLES && !ONLY_HERE.test(said.trouble)) {
      const line = typeof said.line === 'number' && !said.own ? page.lines.split('\n')[said.line - 1]?.trim().slice(0, 200) : ''
      trouble.add(line ? t.inLine(said.trouble.slice(0, 300), line) : said.trouble.slice(0, 300))
    }
    if (said.pressed === true) hear(said)
  }
  /** False when the page didn't answer in time. */
  const tell = async (words: object) => {
    const answer = new Promise<{ empty?: unknown }>((go) => (hear = go))
    frame.contentWindow?.postMessage({ prometheus: words }, '*')
    return Promise.race([answer, wait(STUCK).then(() => false as const)])
  }
  window.addEventListener('message', listen)
  try {
    const address = await shell<string>('preview', { page: withKept(page, {}) })
    const loaded = new Promise((go) => frame.addEventListener('load', () => go(true), { once: true }))
    frame.src = address
    frame.sandbox.add('allow-scripts', 'allow-forms')
    frame.referrerPolicy = 'no-referrer'
    // it must not take the keyboard away from the person, and a browser stops the drawings of a page beside the window
    frame.inert = true
    frame.className = 'try-out'
    document.body.append(frame)
    if (!(await Promise.race([loaded, wait(STUCK).then(() => false)]))) return [t.stuck, ...trouble]
    for (const words of [{ press: true }, { press: true }]) {
      await wait(PAUSE)
      if (!(await tell(words))) return [t.stuck, ...trouble]
    }
    await wait(PAUSE)
    const seen = await tell({ look: true })
    if (!seen) return [t.stuck, ...trouble]
    return seen.empty === true ? [t.empty, ...trouble] : [...trouble]
  } finally {
    frame.remove()
    window.removeEventListener('message', listen)
  }
}

/** Null when there is nothing to open in it. */
async function tryOut({ chatId, messageId, body }: TryOut): Promise<string[] | null> {
  const { messages, versions } = await call<OpenChat>('chat', { id: chatId })
  const all = messages.map((m): Message => (m.id === messageId ? { ...m, body, steps: [], state: 'done', problem: null } : m))
  const { items, places } = findItems(all, null, versions)
  const missed = [...places].some(([ref, p]) => ref.startsWith(messageId) && p.change === 'missed')
  const made = items.filter((i) => (i.kind === 'web' || i.kind === 'diagram') && i.versions.at(-1)!.messageId === messageId).slice(0, PAGES)
  if (!made.length) return missed ? [t.missed] : null
  const trouble: string[] = missed ? [t.missed] : []
  for (const item of made) trouble.push(...(await openPage(wholePage(items, item, item.versions.length - 1))))
  return trouble
}

/** One after the other, so that they don't slow each other down. */
let before: Promise<unknown> = Promise.resolve()

export function useTryingOut() {
  useEffect(() => {
    if (onPhone) return
    const open = (what: TryOut) => {
      before = before.then(() => tryOut(what)).catch(() => null).then((trouble) => call('creation_tried', { ask: what.ask, trouble })).catch(() => null)
    }
    openers.add(open)
    return () => void openers.delete(open)
  }, [])
}
