// What the person pointed at in a creation. It goes to the model with their words, at the end of the question:
// a block for each part, with its name and the lines it comes from. The question itself is the only copy.

import { text } from '../text'

/** One thing, as the page tells it, see core/src/point.js. */
export interface Pointed {
  tag: string
  words: string
  html: string
  /** In a picture that a script draws: from the left, from the top, and how wide and high it is. */
  at: number[] | null
}
export interface Part {
  /** "The button “Start”" */
  name: string
  code: string
}

const t = text.panel.point
const MOST = 6
/** The longest code of one part, in letters. */
const LONG = 1200

const cut = (words: string, most: number) => (words.length > most ? `${words.slice(0, most).trimEnd()}…` : words)
const oneLine = (words: string) => words.replace(/[\s`]+/g, ' ').trim()

/** Null when it doesn't have the right shape. A page could say anything. */
export function asPointed(v: unknown): Pointed[] | null {
  if (!Array.isArray(v) || v.length > MOST) return null
  const ok = v.every((p) => p && typeof p === 'object' && [p.tag, p.words, p.html].every((x) => typeof x === 'string') && (p.at === null || (Array.isArray(p.at) && p.at.length === 4 && p.at.every(Number.isFinite))))
  return ok ? v.map((p) => ({ tag: p.tag.slice(0, 40), words: oneLine(p.words.slice(0, 200)), html: p.html.slice(0, LONG + 1), at: p.at })) : null
}

type Kind = keyof typeof t.kinds
const KINDS: [RegExp, Kind][] = [
  [/^(?:button|summary)$/, 'button'], [/^a$/, 'link'], [/^h[1-6]$/, 'title'], [/^(?:img|svg|canvas|picture|video)$/, 'picture'],
  [/^(?:input|textarea|select)$/, 'field'], [/^(?:p|span|b|i|strong|em|small|li|td|th|label|text|tspan)$/, 'text'], [/^body$/, 'page'],
]
export function nameOf({ tag, words, at }: Pointed): string {
  const kind = KINDS.find(([is]) => is.test(tag))?.[1] ?? 'part'
  if (at) return t.spot(...(at as [number, number, number, number]))
  if (kind === 'page') return t.kinds.page
  return words ? t.named(t.kinds[kind], cut(words, 40)) : t.unnamed(t.kinds[kind])
}

/** The only line that has this in it. */
function lineWith(content: string, find: string): string | null {
  if (find.length < 3) return null
  const at = content.indexOf(find)
  if (at < 0 || content.indexOf(find, at + 1) >= 0) return null
  const from = content.lastIndexOf('\n', at) + 1
  const to = content.indexOf('\n', at + find.length)
  const line = content.slice(from, to < 0 ? undefined : to)
  return line.length <= LONG ? line : null
}

/** The part as it is written there, so the model can find it again. What a script made can look different on the page. */
export function partOf(content: string, p: Pointed, drawn: boolean): Part {
  const [open = ''] = /^<[^>]*>/.exec(p.html) ?? []
  const id = /\sid="([^"]+)"/.exec(open)?.[1]
  const from = p.tag === 'body' ? '' : (id && (lineWith(content, `id="${id}"`) ?? lineWith(content, `id='${id}'`))) || lineWith(content, open) || lineWith(content, p.words)
  return { name: nameOf(p), code: from || (drawn ? p.words : p.tag === 'body' ? '' : p.html) }
}

/** A line of a document as it looks on the screen, without its marks. */
const bare = (line: string) => line.replace(/^\s*(?:#+|[-*+]|\d+[.)]|>)\s+/, '').replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1').replace(/[*_`~|]/g, '')
const tight = (words: string) => words.replace(/\s+/g, '')

/** Words that were selected in a document or in code, with the whole lines they are in. */
export function selected(content: string, words: string, isDocument: boolean): Part {
  const name = t.these(cut(oneLine(words), 40))
  const plain = isDocument ? (line: string) => tight(bare(line)) : tight
  const lines = content.split('\n')
  const find = words.split('\n').map(plain).join('')
  // where each line begins and ends in all of it
  let all = ''
  const ends = lines.map((l) => (all += plain(l)).length)
  const at = find ? all.indexOf(find) : -1
  const from = ends.findIndex((end) => end > at)
  const to = ends.findIndex((end) => end >= at + find.length)
  const code = lines.slice(from, to + 1).join('\n')
  // in several places, so only the words themselves can say which
  if (at < 0 || all.indexOf(find, at + 1) >= 0 || code.length > LONG) return { name, code: cut(words.replace(/^\n+|\s+$/g, ''), LONG) }
  return { name, code }
}

/** The question as it goes to the model. A file of the project is always named, because nothing in the chat says which. */
export function withParts(words: string, parts: Part[], title: string, file = false): string {
  if (file && !parts.length) return `${words.trim()}\n\n\`\`\`part ${t.file(oneLine(title))}\n\`\`\``
  const blocks = parts.map(({ name, code }) => {
    const fence = '`'.repeat(Math.max(3, ...[...code.matchAll(/`{3,}/g)].map((m) => m[0].length + 1)))
    return `${fence}part ${t.within(name, oneLine(title))}\n${code ? `${code}\n` : ''}${fence}`
  })
  return [words.trim(), ...blocks, ...(blocks.length ? [t.only] : [])].join('\n\n')
}

/** The words the person wrote, what they pointed at, and the end of the question that says so. */
export function readParts(body: string): { words: string; parts: Part[]; rest: string } {
  const parts: Part[] = []
  const asked = body.trimEnd()
  const lines = (asked.endsWith(`\n${t.only}`) ? asked.slice(0, -t.only.length) : asked).trimEnd().split('\n')
  while (lines.length) {
    const fence = lines.at(-1)!
    const from = /^`{3,}$/.test(fence) ? lines.findLastIndex((l) => l.startsWith(`${fence}part `)) : -1
    if (from < 0) break
    parts.unshift({ name: lines[from]!.slice(fence.length + 5), code: lines.slice(from + 1, -1).join('\n') })
    lines.length = from
    while (lines.length && !lines.at(-1)!.trim()) lines.pop()
  }
  if (!parts.length) return { words: asked, parts, rest: body.slice(asked.length) }
  const words = lines.join('\n')
  return { words, parts, rest: body.slice(words.length) }
}
