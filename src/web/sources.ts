// The numbers a model writes after what it found on the web, and the pages they stand for.

import type { Link, Parent, PhrasingContent, Root, RootContent } from 'mdast'
import type { Looked, Message, Step, WebSource } from '../types'

// [1], [1, 3] or 【1】
const MARK = /[[【](\d{1,3}(?:\s*,\s*\d{1,3})*)[\]】]/g
const numbers = (list: string) => list.split(',').map(Number)

/** Turns the numbers of known sources into links. Other numbers in brackets are left alone. */
export function cite(text: string, sources: WebSource[]): PhrasingContent[] {
  const out: PhrasingContent[] = []
  let from = 0
  for (const m of text.matchAll(MARK)) {
    const found = numbers(m[1]!).map((n) => sources.find((s) => s.n === n))
    if (found.some((s) => !s)) continue
    // no space before the number, wherever the model put one
    const before = text.slice(from, m.index).replace(/ $/, '')
    if (before) out.push({ type: 'text', value: before })
    out.push(...found.map((s): Link => ({ type: 'link', url: s!.url, title: s!.title, children: [{ type: 'text', value: String(s!.n) }], data: { hProperties: { className: ['cite'] } } })))
    from = m.index + m[0].length
  }
  if (from < text.length) out.push({ type: 'text', value: text.slice(from) })
  return out
}

/** The same for a whole answer, except in code and in links. */
export function remarkCite({ sources }: { sources: WebSource[] }) {
  const walk = (parent: Parent) => {
    parent.children = parent.children.flatMap((c): RootContent[] => {
      if (c.type === 'text') return cite(c.value, sources)
      if ('children' in c && c.type !== 'link' && c.type !== 'linkReference') walk(c as Parent)
      return [c]
    })
  }
  return (tree: Root) => void (sources.length && walk(tree))
}

/** The sources an answer names. When it names none, the ones that were found for it. */
export function named(body: string, known: WebSource[], own: WebSource[]): WebSource[] {
  // brackets in code mean something else, but a document can name sources too
  const words = body.replace(/```[\s\S]*?(?:```|$)|`[^`\n]*`/g, (code) => (/^```(markdown|md)\b/.test(code) ? code : ''))
  const all = new Set([...words.matchAll(MARK)].flatMap((m) => numbers(m[1]!)))
  const some = known.filter((s) => all.has(s.n))
  return some.length ? some : own
}

/** What a step looked up. One that never started, because the model asked wrongly, holds nothing. */
export const lookedIn = (s: Step): Looked => (s.shown as Looked | null) ?? { what: '', sources: [] }

/** What was looked up for an answer. */
export const lookedUp = (m: Message): Looked[] =>
  m.steps.filter((s) => s.tool === 'web_search' || s.tool === 'read_page').map(lookedIn)

/** Each page once, by its number. */
export function pages(all: Looked[]): WebSource[] {
  const out = new Map<number, WebSource>()
  for (const s of all.flatMap((l) => l.sources)) if (!out.has(s.n)) out.set(s.n, s)
  return [...out.values()].sort((a, b) => a.n - b.n)
}

/** An answer to take elsewhere, with its sources written out. */
export const withSources = (body: string, sources: WebSource[]): string =>
  sources.length ? `${body.trimEnd()}\n\n${sources.map((s) => `[${s.n}] ${s.title}: ${s.url}`).join('\n')}` : body

export const siteOf = (url: string) => {
  try {
    return new URL(url).hostname.replace(/^www\./, '')
  } catch {
    return url
  }
}
