import { beforeEach, expect, test, vi } from 'vitest'
import { call } from '../host'
import { get, goTo, leave, onScreen, openChat, openProject, set, show } from '../store'
import type { Chat, OpenChat } from '../types'
import { canOpenBeside, closeBeside, openBeside, turnTo } from './state'

vi.mock('../host', () => ({ call: vi.fn(), asProblem: (e: unknown) => e }))
const chat = (id: string, more: Partial<Chat> = {}) => ({ id, main: false, projectId: null, ...more }) as Chat
const open = (id: string): OpenChat => ({ chat: get().chats.find((c) => c.id === id) ?? chat(id), messages: [], running: null, versions: [] })
const ids = () => onScreen().map((o) => o.chat.id)
const inUse = () => get().open?.chat.id

beforeEach(() => {
  vi.mocked(call).mockImplementation(((_: string, { id }: { id: string }) => Promise.resolve(open(id))) as typeof call)
  goTo('home')
  set({ split: [], chats: [chat('main', { main: true, projectId: 'p' }), chat('act', { projectId: 'p' }), ...['a', 'b', 'c', 'd'].map((id) => chat(id))] })
})

test('a chat opens to the right of the one in use, and three are the most', async () => {
  show(open('a'))
  await openBeside('b')
  turnTo('a')
  await openBeside('c')
  expect([ids(), inUse()]).toEqual([['a', 'c', 'b'], 'c'])
  expect(canOpenBeside(get(), chat('d'))).toBe(false)
  await openBeside('d')
  expect(ids()).toEqual(['a', 'c', 'b'])
})

test('a chat from the list takes the place in use, and one that is there comes into use', async () => {
  show(open('a'))
  await openBeside('b')
  await openChat('c')
  expect([ids(), inUse()]).toEqual([['a', 'c'], 'c'])
  await openChat('a')
  expect([ids(), inUse()]).toEqual([['a', 'c'], 'a'])
})

test('closing one leaves the others, and the last one has the screen to itself', async () => {
  show(open('a'))
  await openBeside('b')
  await openBeside('c')
  closeBeside('c')
  expect([ids(), inUse()]).toEqual([['a', 'b'], 'b'])
  leave((o) => o.chat.id === 'a')
  expect([ids(), inUse(), get().split]).toEqual([['b'], 'b', []])
})

test('a split screen waits while the person looks at a page', async () => {
  show(open('a'))
  await openBeside('b')
  goTo('settings')
  expect(canOpenBeside(get(), chat('c'))).toBe(false)
  await openChat('a')
  expect(ids()).toEqual(['a', 'b'])
  goTo('settings')
  await openChat('c')
  expect(ids()).toEqual(['c'])
})

test('from the page of a project a thread opens beside its main chat', async () => {
  show(open('a'))
  await openBeside('main')
  await openBeside('b')
  openProject('p')
  expect(canOpenBeside(get(), chat('main', { main: true, projectId: 'p' }))).toBe(false)
  expect(canOpenBeside(get(), chat('act', { projectId: 'p' }))).toBe(true)
  await openBeside('act')
  expect([ids(), inUse(), get().view]).toEqual([['main', 'act'], 'act', 'chat'])
})
