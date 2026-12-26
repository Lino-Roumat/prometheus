// Everything models made in any chat. The core hands over the answers, and the same search as in a chat finds
// what is in them, so there is only one idea of what a creation is.

import { useEffect, useState } from 'react'
import { call } from '../host'
import { findItems, type Item, type Version } from '../panel/items'
import { titleOf, whatIs } from '../panel/Card'
import { makers } from '../ears'
import { attempt, useApp } from '../store'
import type { Held, Wanted } from '../links/types'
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
  chats: { chatId: string; answers: (Pick<Message, 'id' | 'body' | 'createdAt' | 'steps'> & { copied: boolean; ended: boolean })[]; versions: Held[] }[]
  marked: Mark[]
  next: number | null
}

/** Code is for reading in its chat. The page of creations is for what can be used or looked at. */
const isShown = (item: Item) => item.kind !== 'code'
/** What a model or a link can be pointed to. Code without a name of its own is only an example now and then. */
const canLink = (item: Item) => isShown(item) || (item.named && !!item.name)

function inChats(chats: Makers['chats']): Made[] {
  return chats.flatMap(({ chatId, answers, versions }) => {
    const when = new Map(answers.map((a) => [a.id, a.createdAt]))
    const { items } = findItems(answers.map((a) => ({ ...a, role: 'assistant', state: a.ended ? 'done' : 'stopped' }) as unknown as Message), null, versions)
    const own = new Set(answers.filter((a) => !a.copied).map((a) => a.id))
    // what came from another chat is listed there, as long as that exists
    const isHere = ({ held, messageId }: Version) => (held ? held.gone && held.changed && !!held.message : own.has(messageId))
    return items.filter((item) => canLink(item) && item.versions.some(isHere)).map((item) => {
      const last = item.versions.at(-1)!
      return { item, chatId, at: last.held?.at ?? when.get(last.messageId)! }
    })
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

/** Several chats have the same one when the chat it was made in is gone. */
const newest = (c: Made, n: number, all: Made[]) => !all.some((o, m) => o.item.id === c.item.id && (o.at > c.at || (o.at === c.at && m < n)))

/** Those that were not deleted, the pinned and the newest first. */
const all = ({ found, marks }: Known): Creation[] =>
  found
    .filter(newest)
    .filter((c) => !marks.get(c.item.id)?.deleted)
    .map((c) => ({ ...c, pinned: !!marks.get(c.item.id)?.pinned, archived: !!marks.get(c.item.id)?.hidden }))
    .sort((a, b) => Number(b.pinned) - Number(a.pinned) || b.at - a.at)

/** `code` for the code with a name as well. */
export function useCreations(projectId = '', code = false) {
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
  const there = known ? all(known).filter((c) => code || isShown(c.item)) : []
  return { all: there.filter((c) => !c.archived), archived: there.filter((c) => c.archived), looking: looking && !known?.found.length, mark }
}

/** Tells the core what there is, for a model that looks for something. */
export function useAnswering() {
  useEffect(() => {
    const answer = ({ ask, projectId, whole }: Wanted) => {
      const about = ({ item, chatId, at, pinned, archived }: Creation) => ({
        id: item.id, name: titleOf(item), kind: whatIs(item), is: item.kind, language: item.language, chatId, at, pinned, archived,
        shared: item.versions.some((v) => v.held), content: item.id === whole ? item.versions.at(-1)!.content : null,
      })
      const look = find(projectId ?? '', (known, last) => {
        if (last) void attempt(call('creations_found', { ask, all: all(known).filter((c) => projectId || isShown(c.item)).map(about) }))
        return true
      })
      void attempt(look)
    }
    makers.add(answer)
    return () => void makers.delete(answer)
  }, [])
}

/** What a creation says now, as the core keeps it. */
export const copyOf = ({ item }: Creation) => ({ id: item.id, name: titleOf(item), kind: item.kind, language: item.language, content: item.versions.at(-1)!.content })
