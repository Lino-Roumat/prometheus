import { expect, test } from 'vitest'
import type { Chat } from '../types'
import { arrange, standOf } from './order'

const chat = (id: string, more: Partial<Chat> = {}): Chat => ({
  id, title: id, named: false, pinned: false, model: null, effort: 'off', createdAt: 0, updatedAt: 0, projectId: 'p', web: false, main: false, branchOf: null, given: false, last: 'done', ...more,
})
const quiet = { asking: [], busy: [], waiting: [] }

test('a thread says what it needs, and one of your own only while it works', () => {
  const now = { asking: [{ step: 's', chat: 'a' }], busy: ['a', 'b', 'c'], waiting: ['c'] }
  expect(['a', 'b', 'c'].map((id) => standOf(now, chat(id, { given: true })))).toEqual(['asks', 'working', 'waiting'])
  expect(standOf(quiet, chat('d', { given: true, last: 'interrupted' }))).toBe('stopped')
  expect(standOf(quiet, chat('d', { last: 'failed' }))).toBe(null)
})

test('threads that were started together stay in their order', () => {
  const chats = [
    chat('three', { given: true, createdAt: 9002, updatedAt: 9100 }),
    chat('one', { given: true, createdAt: 9000, updatedAt: 9300 }),
    chat('mine', { createdAt: 100, updatedAt: 9200 }),
    chat('two', { given: true, createdAt: 9001, updatedAt: 9900 }),
    chat('before', { given: true, createdAt: 10, updatedAt: 40 }),
  ]
  expect(arrange(chats, 'p', quiet).map((t) => t.chat.id)).toEqual(['one', 'two', 'three', 'mine', 'before'])
})

test('what needs you comes first, work keeps its order, and branches follow their chat', () => {
  const chats = [
    chat('main', { main: true }),
    chat('elsewhere', { projectId: 'q' }),
    chat('old', { updatedAt: 1 }),
    chat('new', { updatedAt: 9 }),
    chat('act two', { given: true, createdAt: 2 }),
    chat('act one', { given: true, createdAt: 1 }),
    chat('asks', { given: true, createdAt: 3 }),
    chat('off', { branchOf: 'old', updatedAt: 2 }),
    chat('off again', { branchOf: 'off', createdAt: 5, updatedAt: 3 }),
    chat('from main', { branchOf: 'main', updatedAt: 0 }),
  ]
  const now = { asking: [{ step: 's', chat: 'asks' }], busy: ['act one', 'act two', 'asks'], waiting: ['act two'] }
  const all = arrange(chats, 'p', now)
  expect(all.map((t) => t.chat.id)).toEqual(['asks', 'act one', 'act two', 'new', 'old', 'off', 'off again', 'from main'])
  expect(all.filter((t) => t.under).map((t) => t.chat.id)).toEqual(['off', 'off again'])
})
