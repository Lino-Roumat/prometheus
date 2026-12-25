// What the pictures of a tour are made of: messages and steps as the core sends them, with sample words.

import type { Message, Step } from '../types'

export const step = (tool: string, shown: unknown, state: Step['state'] = 'done'): Step => ({ id: `tour-${tool}-${JSON.stringify(shown).length}`, round: 0, tool, state, shown, bodyAt: 0, thinkingAt: 0, totalMs: 0 })

export const answer = (more: Partial<Message>): Message => ({
  id: 'tour', chatId: 'tour', parentId: null, role: 'assistant', body: '', thinking: '', state: 'done', problem: null, model: null, modelName: null, place: null, thinkingMs: null, totalMs: null, usage: null,
  leftOut: 0, filesLeft: null, factsLeft: 0, memory: null, steps: [], changes: null, createdAt: 0, files: [], versions: [], copied: false, writtenBy: null, brings: [], ...more,
})

export const Asks = ({ words }: { words: string }) => <div className="question"><div className="bubble">{words}</div></div>
