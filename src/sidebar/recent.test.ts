import { expect, test } from 'vitest'
import type { Chat, Project } from '../types'
import { entries, recent } from './recent'

const chat = (id: string, more: Partial<Chat> = {}) => ({ id, projectId: null, pinned: false, parent: null, ...more }) as Chat
const project = (id: string, pinned = false) => ({ id, pinned }) as Project

test('a project is listed once, where one of its chats was used last', () => {
  const chats = [chat('a'), chat('b', { projectId: 'p' }), chat('c', { pinned: true }), chat('d', { projectId: 'q' }), chat('e', { projectId: 'p' }), chat('f', { projectId: 'gone' })]
  const names = entries(chats, [project('p'), project('q', true)]).map((e) => ('chat' in e ? e.chat.id : e.project.id))
  // the pinned ones have a place of their own
  expect(names).toEqual(['a', 'p', 'f'])
})

test('threads that were given a job are only in their project', () => {
  const chats = [chat('a', { projectId: 'p', parent: 'm' }), chat('b', { projectId: 'p' }), chat('c', { parent: 'm' })]
  expect(recent(chats).map((c) => c.id)).toEqual(['b', 'c'])
})
