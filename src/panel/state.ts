// What the side panel shows, for each chat. Forgotten when Prometheus closes.

import { useMemo, useSyncExternalStore } from 'react'
import { useApp } from '../store'
import type { OpenChat } from '../types'
import { findItems, type Found, type Place } from './items'

interface Look {
  on: boolean
  /** The piece being looked at; null means the last one of the chat. */
  ref: string | null
  /** Moves along when a newer version is written. */
  latest: boolean
  /** The answer being written, or the last one that was. */
  watched: string | null
  /** The last piece the panel opened by itself. */
  followed: string | null
  /** The answer during which the person chose for themselves, so the panel no longer moves by itself. */
  mine: string | null
}
const START: Look = { on: false, ref: null, latest: true, watched: null, followed: null, mine: null }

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

function shown(found: Found, look: Look): Place | null {
  const place = look.ref === null ? undefined : found.places.get(look.ref)
  if (place) return look.latest ? { item: place.item, version: place.item.versions.length - 1 } : place
  // the answer it came from is no longer on screen
  const item = found.items.at(-1)
  return item ? { item, version: item.versions.length - 1 } : null
}

export function usePanel() {
  const found = useFound()
  const chatId = useApp((s) => s.open?.chat.id) ?? ''
  const running = useApp((s) => s.open?.running?.messageId ?? null)
  const look = useSyncExternalStore((w) => (watchers.add(w), () => watchers.delete(w)), () => looks[chatId] ?? START)
  const place = useMemo(() => shown(found, look), [found, look])
  const go = (ref: string) => {
    const to = found.places.get(ref)
    if (to) change(chatId, { on: true, ref, latest: to.version === to.item.versions.length - 1, mine: look.watched })
  }
  return {
    found,
    place,
    on: look.on && !!place,
    go,
    toVersion: (n: number) => place?.item.versions[n] && go(place.item.versions[n].ref),
    toggle: () => change(chatId, { on: !(look.on && place), mine: look.watched }),
    /** Shows something as soon as the model starts writing it, unless the person chose otherwise. */
    follow: () => {
      const watched = running ?? look.watched
      // a short piece can be finished before it was ever seen being written
      const newest = watched && found.items.flatMap((i) => i.versions).filter((v) => v.messageId === watched).sort((a, b) => b.at - a.at)[0]
      if (newest && look.mine !== watched && look.followed !== newest.ref) change(chatId, { on: true, ref: newest.ref, latest: true, watched, followed: newest.ref })
      else if (watched !== look.watched) change(chatId, { watched })
    },
  }
}
