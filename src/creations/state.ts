// Everything models made in any chat. The core hands over the answers, and the same search as in a chat finds
// what is in them, so there is only one idea of what a creation is.

import { useEffect, useState } from 'react'
import { call } from '../host'
import { findItems, type Item } from '../panel/items'
import { titleOf, whatIs } from '../panel/Card'
import { makers } from '../ears'
import { attempt, useApp } from '../store'
import type { Message } from '../types'

export interface Creation {
  item: Item
  chatId: string
  /** When its last version was written. */
  at: number
  pinned: boolean
  archived: boolean
}
type Made = Omit<Creation, 'pinned' | 'archived'>
/** `hidden` is in the archive, `deleted` out of every list. */
interface Mark { id: string; pinned: boolean; hidden: boolean; deleted?: boolean }
type Change = Partial<Omit<Mark, 'id'>>
interface Makers {
  /** `copied` is only there because a change needs it. It is listed in the chat it was copied from. */
  chats: { chatId: string; answers: (Pick<Message, 'id' | 'body' | 'createdAt' | 'steps'> & { copied: boolean; ended: boolean })[] }[]
  marked: Mark[]
  next: number | null
}

/** Code is for reading in its chat. This page is for what can be used or looked at. */
const isShown = (item: Item) => item.kind !== 'code'

function inChats(chats: Makers['chats']): Made[] {
  return chats.flatMap(({ chatId, answers }) => {
    const when = new Map(answers.map((a) => [a.id, a.createdAt]))
    const { items } = findItems(answers.map((a) => ({ ...a, role: 'assistant', state: a.ended ? 'done' : 'stopped' }) as unknown as Message), null)
    const own = new Set(answers.filter((a) => !a.copied).map((a) => a.id))
    return items.filter((item) => isShown(item) && item.versions.some((v) => own.has(v.messageId))).map((item) => ({ item, chatId, at: when.get(item.versions.at(-1)!.messageId)! }))
  })
}

interface Known { found: Made[]; marks: Map<string, Mark> }
/** What was found the last time, to have something to show at once. For one project, or for all under ''. */
const before = new Map<string, Known>()

/** Reads through all answers, a part at a time. `shown` hears of each part, and says whether to go on. */
async function find(projectId: string, shown: (known: Known, last: boolean) => boolean) {
  const found: Made[] = []
  let marks = new Map<string, Mark>()
  for (let from: number | null = 0; from !== null;) {
    const part: Makers = await call<Makers>('creations', { from, projectId: projectId || null })
    if (from === 0) marks = new Map(part.marked.map((m) => [m.id, m]))
    found.push(...inChats(part.chats))
    from = part.next
    if (!shown({ found: [...found], marks }, from === null)) return
  }
}

/** Those that were not deleted, the pinned and the newest first. */
const all = ({ found, marks }: Known): Creation[] =>
  found
    .filter((c) => !marks.get(c.item.id)?.deleted)
    .map((c) => ({ ...c, pinned: !!marks.get(c.item.id)?.pinned, archived: !!marks.get(c.item.id)?.hidden }))
    .sort((a, b) => Number(b.pinned) - Number(a.pinned) || b.at - a.at)

export function useCreations(projectId = '') {
  const [, draw] = useState(0)
  const [looking, setLooking] = useState(true)
  // a chat that was answered, renamed or deleted
  const chats = useApp((s) => s.chats)
  useEffect(() => {
    let current = true
    const first = !before.has(projectId)
    const look = find(projectId, (known, last) => {
      if (!current) return false
      // only the first time is each part shown as it comes
      if (first || last) before.set(projectId, known)
      draw((n) => n + 1)
      return true
    })
    void attempt(look).then(() => current && setLooking(false))
    return () => {
      current = false
    }
  }, [chats, projectId])

  const known = before.get(projectId)
  const mark = async (id: string, change: Change) => {
    if ((await attempt(call('creation_mark', { id, ...change }).then(() => true))) === null) return
    // it may be listed on both pages
    for (const { marks } of before.values()) marks.set(id, { ...(marks.get(id) ?? { id, pinned: false, hidden: false }), ...change })
    draw((n) => n + 1)
  }
  const there = known ? all(known) : []
  return { all: there.filter((c) => !c.archived), archived: there.filter((c) => c.archived), looking: looking && !known?.found.length, mark }
}

/** Tells the core what there is, for a model that looks for something. */
export function useAnswering() {
  useEffect(() => {
    const answer = (ask: string) => {
      const look = find('', (known, last) => {
        if (last) void attempt(call('creations_found', { ask, all: all(known).map((c) => ({ id: c.item.id, name: titleOf(c.item), kind: whatIs(c.item), chatId: c.chatId, at: c.at, pinned: c.pinned, archived: c.archived })) }))
        return true
      })
      void attempt(look)
    }
    makers.add(answer)
    return () => void makers.delete(answer)
  }, [])
}
