// What the side panel shows, for each chat. Forgotten when Prometheus closes.

import { useMemo, useSyncExternalStore } from 'react'
import { onPhone } from '../phone/on'
import { useApp } from '../store'
import type { OpenChat } from '../types'
import { contentsOf, type Contents } from './contents'
import { findItems, type Found, type Place } from './items'

/** What the panel is open at. */
export type At =
  | { is: 'all' }
  /** Something a model wrote. `latest` moves along when a newer version is written. */
  | { is: 'piece'; ref: string; latest: boolean }
  /** A file in the project's folder, as one answer changed it, or as the last one did. */
  | { is: 'change'; path: string; messageId?: string }
  | { is: 'file'; id: string }

interface Look {
  on: boolean
  at: At
  /** The answer being written, or the last one that was. */
  watched: string | null
  /** The last piece the panel opened by itself. */
  followed: string | null
  /** The answer during which the person chose for themselves, so the panel no longer moves by itself. */
  mine: string | null
}
const START: Look = { on: false, at: { is: 'all' }, watched: null, followed: null, mine: null }

let looks: Record<string, Look> = {}
const watchers = new Set<() => void>()
function change(chatId: string, to: Partial<Look>) {
  looks = { ...looks, [chatId]: { ...(looks[chatId] ?? START), ...to } }
  watchers.forEach((w) => w())
}

// several parts of the screen ask for the same chat, so it is only worked out once
let last: { open: OpenChat; found: Found } | null = null
function foundIn(open: OpenChat): Found {
  if (last?.open.messages !== open.messages || last.open.running?.messageId !== open.running?.messageId) {
    last = { open, found: findItems(open.messages, open.running?.messageId ?? null) }
  }
  return last!.found
}
const NOTHING: Found = { items: [], answers: new Map(), places: new Map() }

export const useFound = (): Found => useApp((s) => (s.open ? foundIn(s.open) : NOTHING))

const EMPTY: Contents = { questions: [], files: [], changed: [] }
export function useContents(): Contents {
  const messages = useApp((s) => s.open?.messages)
  const running = useApp((s) => s.open?.running?.messageId ?? null)
  return useMemo(() => (messages ? contentsOf(messages, running) : EMPTY), [messages, running])
}

/** Null when the answer it came from is no longer on screen. */
function shown(found: Found, at: At): Place | null {
  const place = at.is === 'piece' && found.places.get(at.ref)
  if (!place) return null
  return at.latest ? { item: place.item, version: place.item.versions.length - 1 } : place
}

export function usePanel() {
  const found = useFound()
  const chatId = useApp((s) => s.open?.chat.id) ?? ''
  const running = useApp((s) => s.open?.running?.messageId ?? null)
  const look = useSyncExternalStore((w) => (watchers.add(w), () => watchers.delete(w)), () => looks[chatId] ?? START)
  const place = useMemo(() => shown(found, look.at), [found, look.at])
  const show = (at: At) => change(chatId, { on: true, at, mine: look.watched })
  const go = (ref: string) => {
    const to = found.places.get(ref)
    if (to) show({ is: 'piece', ref, latest: to.version === to.item.versions.length - 1 })
  }
  return {
    found,
    place,
    on: look.on,
    at: look.at,
    show,
    go,
    toVersion: (n: number) => place?.item.versions[n] && go(place.item.versions[n].ref),
    toggle: () => change(chatId, { on: !look.on, mine: look.watched }),
    /** Shows something as soon as the model starts writing it, unless the person chose otherwise.
     *  On a phone it would cover the answer, so there the person opens it. */
    follow: () => {
      const watched = running ?? look.watched
      // a short piece can be finished before it was ever seen being written
      const newest = watched && found.items.flatMap((i) => i.versions).filter((v) => v.messageId === watched).sort((a, b) => b.at - a.at)[0]
      if (newest && look.mine !== watched && look.followed !== newest.ref) change(chatId, { on: look.on || !onPhone, at: { is: 'piece', ref: newest.ref, latest: true }, watched, followed: newest.ref })
      else if (watched !== look.watched) change(chatId, { watched })
    },
  }
}
