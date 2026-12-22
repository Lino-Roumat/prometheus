import type { Message, Words } from './types'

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
