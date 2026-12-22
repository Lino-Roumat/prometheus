import type { Message, Step, Words } from './types'

/** Adds the words that just arrived. Returns null when some were missed, so the chat must be read again. */
export function addWords(m: Message, w: Words): Message | null {
  if (w.bodyAt > m.body.length || w.thinkingAt > m.thinking.length) return null
  // words that are already there are not added twice
  const body = m.body.slice(0, w.bodyAt) + w.body
  const thinking = m.thinking.slice(0, w.thinkingAt) + w.thinking
  return {
    ...m,
    state: 'running',
    body: body.length > m.body.length ? body : m.body,
    thinking: thinking.length > m.thinking.length ? thinking : m.thinking,
    thinkingMs: w.thinkingMs ?? m.thinkingMs,
  }
}

/** Puts in a step that began, went on or ended. Returns null when words before it were missed. */
export function putStep(m: Message, step: Step): Message | null {
  if (step.bodyAt > m.body.length) return null
  const known = m.steps.some((s) => s.id === step.id)
  return { ...m, state: 'running', steps: known ? m.steps.map((s) => (s.id === step.id ? step : s)) : [...m.steps, step] }
}
