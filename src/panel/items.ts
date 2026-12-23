// Puts the pieces of a whole chat together: the same file written again is a new version of it.

import { told } from '../steps/say'
import type { Message } from '../types'
import { findPieces, type Kind, type Part, type Piece } from './find'

export interface Version {
  /** Where it was written: the answer, and which piece of it. */
  ref: string
  messageId: string
  content: string
  /** Being written right now. */
  live: boolean
  /** The answer stopped before its end. */
  cut: boolean
  /** Its place in the chat, to know what came before what. */
  at: number
}
export interface Item {
  /** Where its first version was written. It stays the same when there are more. */
  id: string
  kind: Kind
  name: string | null
  named: boolean
  language: string
  versions: Version[]
}
export type Shown = { type: 'text'; text: string } | { type: 'card'; ref: string }

export interface Place {
  item: Item
  version: number
}

export interface Found {
  items: Item[]
  /** What to draw for each answer. */
  answers: Map<string, Shown[]>
  /** Which version each card stands for. A screen remembers a ref, because a piece that is still
   *  being written can turn out to be a new version of something else. */
  places: Map<string, Place>
}

// an answer that did not change is not read again while another one is being written
const read = new WeakMap<Message, Part[]>()
function partsOf(m: Message): Part[] {
  let parts = read.get(m)
  if (!parts) read.set(m, (parts = findPieces(told(m).answer)))
  return parts
}

const plainName = (name: string) => name.trim().toLowerCase().replace(/\\/g, '/').replace(/^\.\//, '')

const linesOf = (text: string) => new Set(text.split('\n').map((l) => l.trim()).filter((l) => l.length > 3))
/** At least half of the lines are shared. */
function alike(a: string, b: string): boolean {
  const [x, y] = [linesOf(a), linesOf(b)]
  let same = 0
  for (const l of x) if (y.has(l)) same++
  return same > 0 && (2 * same) / (x.size + y.size) >= 0.5
}

/** Models often forget the name the second time, so a close copy also counts as the same thing. */
function sameThing(items: Item[], p: Piece, messageId: string): Item | undefined {
  const named = p.name && items.find((i) => i.kind === p.kind && i.name && plainName(i.name) === plainName(p.name!))
  if (named) return named
  return items.findLast((i) => {
    const last = i.versions.at(-1)!
    return i.kind === p.kind && !(i.named && p.named) && last.messageId !== messageId && (p.kind !== 'code' || i.language === p.language) && alike(last.content, p.content)
  })
}

export function findItems(messages: Message[], running: string | null): Found {
  const items: Item[] = []
  const answers: Found['answers'] = new Map()
  const places: Found['places'] = new Map()
  let at = 0
  for (const m of messages) {
    if (m.role !== 'assistant') continue
    answers.set(m.id, partsOf(m).map((p): Shown => {
      if (p.type === 'text') return p
      const ref = `${m.id}/${p.at}`
      const version: Version = { ref, messageId: m.id, content: p.content, live: !p.closed && m.id === running, cut: !p.closed && m.id !== running, at: at++ }
      let item = sameThing(items, p, m.id)
      if (!item) {
        item = { id: ref, kind: p.kind, name: p.name, named: p.named, language: p.language, versions: [version] }
        items.push(item)
      } else {
        if (p.named) [item.name, item.named] = [p.name, true]
        else if (!item.named && p.name) item.name = p.name
        // written again without a change
        if (item.versions.at(-1)!.content !== p.content) item.versions.push(version)
      }
      places.set(ref, { item, version: item.versions.length - 1 })
      return { type: 'card', ref }
    }))
  }
  return { items, answers, places }
}
