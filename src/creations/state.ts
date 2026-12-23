// Everything models made in any chat. The core hands over the answers, and the same search as in a chat finds
// what is in them, so there is only one idea of what a creation is.

import { useEffect, useState } from 'react'
import { call } from '../host'
import { findItems, type Item } from '../panel/items'
import { attempt, useApp } from '../store'
import type { Message } from '../types'

export interface Creation {
  item: Item
  chatId: string
  /** When its last version was written. */
  at: number
  pinned: boolean
}
interface Mark { id: string; pinned: boolean; hidden: boolean }
interface Makers {
  chats: { chatId: string; answers: Pick<Message, 'id' | 'body' | 'createdAt' | 'steps'>[] }[]
  marked: Mark[]
  next: number | null
}

/** Code is for reading in its chat. This page is for what can be used or looked at. */
const isShown = (item: Item) => item.kind !== 'code'

function inChats(chats: Makers['chats']): Omit<Creation, 'pinned'>[] {
  return chats.flatMap(({ chatId, answers }) => {
    const when = new Map(answers.map((a) => [a.id, a.createdAt]))
    const { items } = findItems(answers.map((a) => ({ ...a, role: 'assistant' }) as Message), null)
    return items.filter(isShown).map((item) => ({ item, chatId, at: when.get(item.versions.at(-1)!.messageId)! }))
  })
}

/** What was found the last time, to have something to show at once. */
let known: { found: Omit<Creation, 'pinned'>[]; marks: Map<string, Mark> } | null = null

export function useCreations() {
  const [, draw] = useState(0)
  const [looking, setLooking] = useState(true)
  // a chat that was answered, renamed or deleted
  const chats = useApp((s) => s.chats)
  useEffect(() => {
    let current = true
    const first = !known
    const look = async () => {
      const found: Omit<Creation, 'pinned'>[] = []
      let marks = new Map<string, Mark>()
      for (let from: number | null = 0; from !== null;) {
        const part: Makers | null = await attempt(call<Makers>('creations', { from }))
        if (!current) return
        if (!part) break
        if (from === 0) marks = new Map(part.marked.map((m) => [m.id, m]))
        found.push(...inChats(part.chats))
        // only the first time is each part shown as it comes
        if (first || part.next === null) known = { found: [...found], marks }
        from = part.next
        draw((n) => n + 1)
      }
      setLooking(false)
    }
    void look()
    return () => {
      current = false
    }
  }, [chats])

  const mark = async (id: string, change: { pinned?: boolean; hidden?: boolean }) => {
    if ((await attempt(call('creation_mark', { id, ...change }).then(() => true))) === null || !known) return
    known.marks.set(id, { ...(known.marks.get(id) ?? { id, pinned: false, hidden: false }), ...change })
    draw((n) => n + 1)
  }
  const all = (known?.found ?? [])
    .filter((c) => !known!.marks.get(c.item.id)?.hidden)
    .map((c): Creation => ({ ...c, pinned: !!known!.marks.get(c.item.id)?.pinned }))
    .sort((a, b) => Number(b.pinned) - Number(a.pinned) || b.at - a.at)
  return { all, looking: looking && !known?.found.length, mark }
}
