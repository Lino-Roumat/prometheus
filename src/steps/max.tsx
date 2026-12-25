// How the steps of Max look: each time the model goes over the question again is one. See core/src/chat/max.

import { text } from '../text'
import type { Message, Step } from '../types'
import { field, value, type Kind } from './field'

const t = text.max
const PASS = 'max'

/** One time over the question. Other tools can be used within it. */
export const isPass = (s?: Step) => s?.tool === PASS

/** What runs now: a tool rather than the pass it is used in. */
export const runs = (m: Message) => m.steps.findLast((s) => s.state === 'running')

/** There is an answer already while it goes on, so stopping gives something. */
export const canTake = (m: Message) => m.steps.some((s) => isPass(s) && s.state === 'done')

const number = (s: Step, name: string) => Number(value(s, name) ?? 0)

const now = (s: Step) => {
  const [n, of] = [number(s, 'n'), number(s, 'of')]
  switch (field(s, 'what')) {
    case 'compare': return t.comparing
    case 'open': return t.opening(of)
    case 'improve': return t.improving
    case 'check': return t.checking(n)
    case 'review': return t.reviewing(n)
    default: return n > 1 ? t.trying(n, of) : t.first
  }
}

const done = (s: Step) => {
  const [n, of] = [number(s, 'n'), number(s, 'of')]
  switch (field(s, 'what')) {
    case 'compare': return t.compared
    case 'open': return s.state === 'failed' ? t.notOpened : t.opened(of, number(s, 'broken'))
    case 'improve': return t.improved
    case 'check': return t.checked(n)
    case 'review': return t.reviewed(n)
    default: return s.state === 'failed' ? t.nothing(n, of) : t.tried(n, of)
  }
}

const pass: Kind = { mood: 'think', now, line: done, more: (s) => s.state === 'failed' && field(s, 'what') !== 'open' && t.noUse }

const calculate: Kind = {
  mood: 'run',
  now: () => t.calculating,
  line: (s) => (s.state === 'failed' ? t.miscalculated : t.calculated),
  more: (s) => (
    <>
      {field(s, 'code') && <pre className="command">{field(s, 'code')}</pre>}
      {field(s, 'result') && <pre className="output">{field(s, 'result')}</pre>}
    </>
  ),
}

export const maxKinds: Record<string, Kind> = { [PASS]: pass, calculate }
