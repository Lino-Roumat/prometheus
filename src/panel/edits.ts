// A change to something a model wrote before: only the lines that become different, instead of all of it again.
// How to write one is told to models in core/src/chat/prompt.rs.

export interface Swap {
  find: string
  put: string
}

const FROM = /^\s*<{4,}\s*(?:SEARCH|FIND|ORIGINAL|OLD)\b/i
const TO = /^\s*={4,}\s*$/
const END = /^\s*>{4,}\s*(?:REPLACE|UPDATED|NEW|CHANGED)?\s*$/i
/** What may still become the first mark, while it is being written. */
const BEGINS = /^\s*(?:<{0,3}|<{4,}\s*[a-z]{0,7})$/i

/** "The rest stays the same": a fragment, not something to open or keep. */
export const FRAGMENT = /^\s*(?:\/\/|#|--|;|<!--|\/\*|\{\/\*)?\s*(?:\.\.\.|…)\s*(?:$|.*(?:rest|existing|same|remaining|previous|unchanged|other)|(?:-->|\*\/))/im

/** A linked file reaches the model between two such marks, see `file_block` in core/src/chat/parts.rs, and a small
 *  model copies the last one along with the end of the file. */
const bare = (lines: string[]) => {
  const words = lines.join('\n')
  return /<file[\s>]/i.test(words) ? words : words.replace(/\n[ \t]*<\/file>\s*$/i, '')
}

/** Null for something that is written whole. Empty while that can't be known yet. */
export function swapsOf(content: string, closed: boolean): Swap[] | null {
  if (!closed && BEGINS.test(content)) return []
  const lines = content.split('\n')
  if (!lines.some((l) => FROM.test(l))) return null
  const out: { find: string[]; put: string[] | null }[] = []
  let into: string[] | null = null
  for (const line of lines) {
    if (FROM.test(line)) {
      out.push({ find: [], put: null })
      into = out.at(-1)!.find
    } else if (TO.test(line) && into && into === out.at(-1)!.find) into = out.at(-1)!.put = []
    else if (END.test(line)) into = null
    else into?.push(line)
  }
  // without the second mark nobody knows what goes there, and it must not turn into nothing
  return out.map(({ find, put }) => ({ find: put ? bare(find) : '', put: put ? bare(put) : '' }))
}

interface Line {
  n: number
  text: string
}
const filled = (text: string): Line[] => text.split('\n').map((l, n) => ({ n, text: l.trim() })).filter((l) => l.text)
const indent = (line: string) => /^[ \t]*/.exec(line)![0]

/** Where these lines are, without looking at blank lines and at how far they are indented. */
function places(all: Line[], some: Line[]): [number, number][] {
  const out: [number, number][] = []
  for (let i = 0; some.length && i + some.length <= all.length; i++)
    if (some.every((l, k) => l.text === all[i + k]!.text)) out.push([all[i]!.n, all[i + some.length - 1]!.n])
  return out
}

/** Moves lines as far to the right or left as the place they go to. */
function moved(put: string, from: string, to: string): string {
  if (from === to) return put
  return put.split('\n').map((l) => (!l.trim() ? l : l.startsWith(from) ? to + l.slice(from.length) : l)).join('\n')
}

function swap(content: string, { find, put }: Swap): string | null {
  if (!find.trim() || (FRAGMENT.test(put) && !FRAGMENT.test(find))) return null
  const all = filled(content)
  const some = filled(find)
  let there = places(all, some)
  if (there.length > 1) {
    // the same lines in several places: how they are indented may tell which ones are meant
    const lines = content.split('\n')
    const first = find.split('\n').find((l) => l.trim())!
    there = there.filter(([from]) => lines[from]!.trimEnd() === first.trimEnd())
  }
  if (there.length === 1) {
    const [from, to] = there[0]!
    const lines = content.split('\n')
    const words = moved(put, indent(find.split('\n').find((l) => l.trim())!), indent(lines[from]!))
    return [...lines.slice(0, from), ...(put.trim() ? [words.replace(/^(?:[ \t]*\n)+|(?:\n[ \t]*)+$/g, '')] : []), ...lines.slice(to + 1)].join('\n')
  }
  if (there.length) return null
  // a part of a line
  const at = content.indexOf(find.trim())
  if (at >= 0 && content.indexOf(find.trim(), at + 1) < 0) return content.slice(0, at) + put.trim() + content.slice(at + find.trim().length)
  // models sometimes repeat a change they made before
  return places(all, filled(put)).length === 1 ? content : null
}

/** All of it with the changes in it, or null when one of them has no clear place. A half of them could break it. */
export function changed(content: string, swaps: Swap[]): string | null {
  let now: string | null = content
  for (const s of swaps) if ((now = swap(now, s)) === null) return null
  return swaps.length ? now : null
}
