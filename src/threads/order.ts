// How far the conversations of a project are, and the tree they make.

import type { State } from '../store'
import type { Chat } from '../types'

export type Stand = 'asks' | 'failed' | 'working' | 'waiting' | 'stopped' | 'done'
/** The ones the person can do something about come first. */
const ORDER: (Stand | null)[] = ['asks', 'failed', 'working', 'waiting', 'stopped', 'done', null]

type Now = Pick<State, 'asking' | 'busy' | 'waiting' | 'chats'>

/** The threads below a chat that a job of its own still waits for. */
function below(s: Now, id: string): Chat[] {
  return s.chats.filter((c) => c.parent === id).flatMap((c) => [c, ...below(s, c.id)])
}

/** Null for a chat the person started that has nothing to say: it shows its date. */
export function standOf(s: Now, c: Chat): Stand | null {
  if (s.asking.some((q) => q.chat === c.id)) return 'asks'
  if (s.busy.includes(c.id)) return s.waiting.includes(c.id) ? 'waiting' : 'working'
  if (!c.parent) return null
  if (c.waits) {
    // it is done when its own threads are, and what they need is what it needs
    const all = below(s, c.id).filter((t) => s.busy.includes(t.id))
    return all.some((t) => s.asking.some((q) => q.chat === t.id)) ? 'asks' : all.length ? 'working' : 'stopped'
  }
  if (c.last === 'failed') return 'failed'
  return c.last === 'stopped' || c.last === 'interrupted' ? 'stopped' : c.last === 'done' ? 'done' : 'working'
}

export interface Thread {
  chat: Chat
  stand: Stand | null
  /** How far below the first line of the tree it is. */
  depth: number
}

const place = (t: Thread) => ORDER.indexOf(t.stand === 'done' ? null : t.stand)
/** Threads that were started within this time of each other were started together. */
const TOGETHER = 2000

/** When something last happened in each of them. Those that were started together count as one. */
function uses(all: Chat[]): Map<string, number> {
  const out = new Map<string, number>()
  let batch: Chat[] = []
  for (const c of [...all].sort((a, b) => a.createdAt - b.createdAt)) {
    const last = batch.at(-1)
    batch = c.parent && last?.parent && c.createdAt - last.createdAt < TOGETHER ? [...batch, c] : [c]
    const latest = Math.max(...batch.map((x) => x.updatedAt))
    batch.forEach((x) => out.set(x.id, latest))
  }
  return out
}

/** All conversations of a project: its main chat first, and each one followed by the threads that got their job
 *  from it and the ones that were branched off. */
export function treeOf(projectId: string, now: Now): Thread[] {
  const all = now.chats.filter((c) => c.projectId === projectId)
  const over = (c: Chat) => [c.parent, c.branchOf].find((id) => all.some((x) => x.id === id)) ?? null
  const used = uses(all)
  // work that is under way keeps the order it was given in, and for the rest the newest comes first
  const before = (a: Thread, b: Thread) =>
    place(a) - place(b) || (a.stand === null || a.stand === 'done' ? used.get(b.chat.id)! - used.get(a.chat.id)! : 0) || a.chat.createdAt - b.chat.createdAt
  /** Each chat right below this one, with everything below it. */
  const under = (id: string | null, depth: number): Thread[][] =>
    all
      .filter((c) => over(c) === id)
      .map((chat) => [{ chat, stand: standOf(now, chat), depth }, ...under(chat.id, depth + 1).flat()])
      // one that needs the person brings those above it to the top
      .map((group) => ({ group, first: [...group].sort(before)[0]!, main: group[0]!.chat.main }))
      .sort((a, b) => Number(b.main) - Number(a.main) || before(a.first, b.first))
      .map((x) => x.group)
  return under(null, 0).flat()
}
