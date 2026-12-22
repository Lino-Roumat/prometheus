// The numbers a model writes after what it found on the web, and the pages they stand for.

import type { Link, Parent, PhrasingContent, Root, RootContent } from 'mdast'
import type { WebSource } from '../types'

// [1], [1, 3] or 【1】
const MARK = /[[【](\d{1,2}(?:\s*,\s*\d{1,2})*)[\]】]/g

/** Turns the numbers of known sources into links. Other numbers in brackets are left alone. */
export function cite(text: string, sources: WebSource[]): PhrasingContent[] {
  const out: PhrasingContent[] = []
  let from = 0
  for (const m of text.matchAll(MARK)) {
    const found = m[1]!.split(',').map((n) => sources.find((s) => s.n === Number(n)))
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

/** The sources an answer names, or all of them when it names none. */
export function named(body: string, sources: WebSource[]): WebSource[] {
  const words = body.replace(/```[\s\S]*?(?:```|$)|`[^`\n]*`/g, '')
  const numbers = new Set([...words.matchAll(MARK)].flatMap((m) => m[1]!.split(',').map(Number)))
  const some = sources.filter((s) => numbers.has(s.n))
  return some.length ? some : sources
}

export const siteOf = (url: string) => {
  try {
    return new URL(url).hostname.replace(/^www\./, '')
  } catch {
    return url
  }
}
