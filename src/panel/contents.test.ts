import { expect, test } from 'vitest'
import type { Changes, Message } from '../types'
import { contentsOf, kindOf } from './contents'

const message = (id: string, more: Partial<Message> = {}) => ({ id, role: 'assistant', body: '', files: [], changes: null, ...more }) as unknown as Message
const changes = (state: Changes['state'], ...all: [Changes['changes'][number]['kind'], string][]): Changes => ({ state, cutShort: false, leftOut: {}, changes: all.map(([kind, path]) => ({ kind, path })) })

test('a file changed twice is listed once, with both times', () => {
  const { changed } = contentsOf([
    message('a', { changes: changes('done', ['new', 'a.js'], ['changed', '.git']) }),
    message('b', { changes: changes('done', ['new', 'b.js']) }),
    message('c', { changes: changes('done', ['changed', 'a.js']) }),
  ], null)
  expect(changed.map((f) => [f.path, kindOf(f), f.times.map((t) => t.messageId)])).toEqual([['a.js', 'new', ['a', 'c']], ['b.js', 'new', ['b']]])
})

test('what was undone or is still being written is left out', () => {
  const all = [message('a', { changes: changes('undone', ['new', 'a.js']) }), message('b', { changes: changes('running', ['new', 'b.js']) })]
  expect(contentsOf(all, 'b').changed).toEqual([])
})

test('questions keep their order, files come newest first', () => {
  const file = (id: string) => ({ id, name: id, kind: 'text' as const, size: 1 })
  const { questions, files } = contentsOf([message('q', { role: 'user', files: [file('1')] }), message('a'), message('w', { role: 'user', writtenBy: 'answers' }), message('b'), message('r', { role: 'user', files: [file('2'), file('1')] })], null)
  expect(questions.map((q) => q.id)).toEqual(['q', 'r'])
  expect(files.map((f) => f.id)).toEqual(['2', '1'])
})
