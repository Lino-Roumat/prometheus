// What a model says between its steps, such as "Let me look at the file". Short words like that are shown
// among the steps, so the answer itself stays clean. Anything longer may be part of the answer and stays there.

import type { Message, Step } from '../types'

const SHORT = 300

export interface Told {
  /** What was said before the step at this place. */
  before: Map<number, string>
  /** The answer without it. */
  answer: string
}

const read = new WeakMap<Message, Told>()

/** Works on one message, which is a new object whenever something in it changes. */
export function told(m: Message): Told {
  let t = read.get(m)
  if (!t) read.set(m, (t = split(m.body, m.steps)))
  return t
}

function split(body: string, steps: Step[]): Told {
  const before = new Map<number, string>()
  const kept: string[] = []
  let from = 0
  steps.forEach((s, n) => {
    if (n > 0 && steps[n - 1]!.round === s.round) return
    const words = body.slice(from, s.bodyAt).trim()
    from = Math.max(from, s.bodyAt)
    if (!words) return
    if (words.length <= SHORT && !words.includes('```')) before.set(n, words)
    else kept.push(words)
  })
  const rest = body.slice(from)
  if (!steps.length) return { before, answer: body }
  if (rest.trim()) kept.push(rest.trimStart())
  return { before, answer: kept.join('\n\n') }
}
