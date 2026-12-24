// How far the threads of a project are, and in which order they are shown.

import type { State } from '../store'
import type { Chat } from '../types'

export type Stand = 'asks' | 'failed' | 'working' | 'waiting' | 'stopped' | 'done'
/** The ones the person can do something about come first. */
const ORDER: (Stand | null)[] = ['asks', 'failed', 'working', 'waiting', 'stopped', 'done', null]

type Now = Pick<State, 'asking' | 'busy' | 'waiting'>

/** Null for a chat the person started that has nothing to say: it shows its date. */
export function standOf(s: Now, c: Chat): Stand | null {
  if (s.asking.some((q) => q.chat === c.id)) return 'asks'
  if (s.busy.includes(c.id)) return s.waiting.includes(c.id) ? 'waiting' : 'working'
  if (!c.given) return null
  if (c.last === 'failed') return 'failed'
  return c.last === 'stopped' || c.last === 'interrupted' ? 'stopped' : c.last === 'done' ? 'done' : 'working'
}

export interface Thread {
  chat: Chat
  stand: Stand | null
  /** It is shown under the chat it was branched off from. */
  under: boolean
}

const place = (t: Thread) => ORDER.indexOf(t.stand === 'done' ? null : t.stand)
/** Threads that were started within this time of each other were started together. */
const TOGETHER = 2000

/** When something last happened in each of them. Those that were started together count as one. */
function uses(all: Thread[]): Map<Thread, number> {
  const out = new Map<Thread, number>()
  let batch: Thread[] = []
  for (const t of [...all].sort((a, b) => a.chat.createdAt - b.chat.createdAt)) {
    const last = batch.at(-1)
    batch = t.chat.given && last?.chat.given && t.chat.createdAt - last.chat.createdAt < TOGETHER ? [...batch, t] : [t]
    const latest = Math.max(...batch.map((x) => x.chat.updatedAt))
    batch.forEach((x) => out.set(x, latest))
  }
  return out
}

/** The threads of a project, each followed by its branches. */
export function arrange(chats: Chat[], projectId: string, now: Now): Thread[] {
  const all = chats.filter((c) => c.projectId === projectId && !c.main).map((chat) => ({ chat, stand: standOf(now, chat), under: false }))
  const known = new Map(all.map((t) => [t.chat.id, t]))
  // a branch of a branch goes with the first one
  const root = (t: Thread): Thread => {
    const from = t.chat.branchOf ? known.get(t.chat.branchOf) : undefined
    return from ? root(from) : t
  }
  const used = uses(all)
  // work that is under way keeps the order it was given in, and for the rest the newest comes first
  const before = (a: Thread, b: Thread) => place(a) - place(b) || (a.stand === null || a.stand === 'done' ? used.get(b)! - used.get(a)! : 0) || a.chat.createdAt - b.chat.createdAt
  const groups = new Map<Thread, Thread[]>()
  for (const t of all) {
    const top = root(t)
    if (t !== top) t.under = true
    groups.set(top, [...(groups.get(top) ?? []), t])
  }
  const first = (g: Thread[]) => [...g].sort(before)[0]!
  return [...groups]
    .sort(([, a], [, b]) => before(first(a), first(b)))
    .flatMap(([top, g]) => [top, ...g.filter((t) => t !== top).sort((a, b) => a.chat.createdAt - b.chat.createdAt)])
}
