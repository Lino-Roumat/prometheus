// Puts the pieces of a whole chat together: the same file written again is a new version of it.

import { told } from '../steps/say'
import type { Held } from '../links/types'
import type { Message } from '../types'
import { changed, type Swap } from './edits'
import { findPieces, ownTitle, type Kind, type Part, type Piece } from './find'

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
  /** When no answer of this chat holds it: where it came from. */
  held?: Held
}
export interface Item {
  /** Where its first version was written. It stays the same when there are more. */
  id: string
  kind: Kind
  name: string | null
  named: boolean
  language: string
  versions: Version[]
  /** A model is writing a change to it right now. The change goes in when the answer is done. */
  changing: boolean
  /** The last change had no clear place in it, so nothing was changed. */
  missed: boolean
}
/** The id of a version that no answer holds. */
export const refOf = (file: string) => `file/${file}`
export type Shown = { type: 'text'; text: string } | { type: 'card'; ref: string }

export interface Place {
  item: Item
  version: number
  /** For a change that is not in this version: it is being written, stopped before its end, or had no clear place. */
  change?: 'live' | 'cut' | 'missed'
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

/** Which of them a change is about. Its exact words say more than its name does. `before` is what this answer changed already. */
function changedBy(items: Item[], p: Piece, before: Map<Item, Changing>, ended: boolean): Item | undefined {
  const named = p.name ? items.filter((i) => i.name && plainName(i.name) === plainName(p.name!)) : []
  // so far nothing says that it isn't written whole
  if (!p.content.trim()) return named[0]
  const others = items.filter((i) => !named.includes(i)).reverse()
  const near = [...named, ...others.filter((i) => i.kind === p.kind), ...others.filter((i) => i.kind !== p.kind)]
  const fits = (i: Item) => changed(i.versions.at(-1)!.content, [...(before.get(i)?.swaps ?? []), ...p.swaps!]) !== null
  return ((p.closed || ended) && near.find(fits)) || near[0]
}

interface Changing {
  refs: string[]
  swaps: Swap[]
  cut: boolean
}

/** Puts the creations of a chat together. `held` is what it holds besides its own words. */
export function findItems(messages: Message[], running: string | null, held: Held[] = []): Found {
  const items: Item[] = []
  const answers: Found['answers'] = new Map()
  const places: Found['places'] = new Map()
  let at = 0
  const own = new Set(messages.map((m) => m.id))
  const elsewhere = held.filter((b) => !b.message || !own.has(b.message)).sort((a, b) => a.at - b.at)
  const bring = (b: Held) => {
    const ref = refOf(b.file)
    // what is only shown here is nothing this answer wrote
    const version: Version = { ref, messageId: (b.changed && b.message) || '', content: b.content, live: false, cut: false, at: at++, held: b }
    let item = items.find((i) => i.id === b.creation)
    if (!item) items.push((item = { id: b.creation, kind: b.kind, name: b.name, named: true, language: b.language, versions: [version], changing: false, missed: false }))
    else if (item.versions.at(-1)!.content !== b.content) item.versions.push(version)
    item.missed = false
    places.set(ref, { item, version: item.versions.length - 1 })
  }
  /** Changed in the words of this chat, something from another one becomes a creation of its own. */
  const isOwn = (item: Item, ref: string) => {
    if (item.versions.every((v) => v.held)) item.id = ref
  }
  for (const m of messages) {
    while (elsewhere[0] && elsewhere[0].at < m.createdAt) bring(elsewhere.shift()!)
    held.filter((b) => b.message === m.id).forEach(bring)
    if (m.role !== 'assistant') continue
    const changes = new Map<Item, Changing>()
    // small models sometimes leave out the last marks, but this one had no more to say
    const ended = m.state === 'done' && !m.problem
    answers.set(m.id, partsOf(m).flatMap((p): Shown | Shown[] => {
      if (p.type === 'text') return p
      const ref = `${m.id}/${p.at}`
      const about = p.swaps && changedBy(items, p, changes, ended)
      if (about) {
        const { refs, swaps, cut } = changes.get(about) ?? { refs: [], swaps: [], cut: false }
        changes.set(about, { refs: [...refs, ref], swaps: [...swaps, ...p.swaps!], cut: cut || !(p.closed || ended) })
        // models write a block for each place that changes, and one card stands for all of them
        return refs.length ? [] : { type: 'card', ref }
      }
      // about something that isn't here
      if (p.swaps?.length) return { type: 'text', text: `\`\`\`${p.language}\n${p.content}\n\`\`\`` }
      const version: Version = { ref, messageId: m.id, content: p.content, live: !p.closed && m.id === running, cut: !p.closed && m.id !== running, at: at++ }
      let item = sameThing(items, p, m.id)
      if (!item) {
        item = { id: ref, kind: p.kind, name: p.name, named: p.named, language: p.language, versions: [version], changing: false, missed: false }
        items.push(item)
      } else {
        if (p.named) [item.name, item.named] = [p.name, true]
        else if (!item.named && p.name) item.name = p.name
        // written again without a change
        if (item.versions.at(-1)!.content !== p.content) isOwn(item, ref)
        if (item.versions.at(-1)!.content !== p.content) item.versions.push(version)
        item.missed = false
      }
      places.set(ref, { item, version: item.versions.length - 1 })
      return { type: 'card', ref }
    }))
    // all changes of an answer go in together, once it is done, because a half of them could break it
    for (const [item, { refs, swaps, cut }] of changes) {
      const last = item.versions.at(-1)!
      const content = m.id === running || cut ? null : changed(last.content, swaps)
      const change = m.id === running ? 'live' : cut ? 'cut' : content === null ? 'missed' : undefined
      item.changing = change === 'live'
      item.missed = change === 'missed'
      if (content !== null && content !== last.content) {
        isOwn(item, refs[0]!)
        item.versions.push({ ref: refs[0]!, messageId: m.id, content, live: false, cut: false, at: at++ })
        if (!item.named) item.name = ownTitle(item.kind, content) ?? item.name
      }
      for (const ref of refs) places.set(ref, { item, version: item.versions.length - 1, change })
    }
  }
  elsewhere.forEach(bring)
  return { items, answers, places }
}
