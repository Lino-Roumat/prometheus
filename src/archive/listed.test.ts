import { expect, test } from 'vitest'
import type { State } from '../store'
import type { Chat, Project } from '../types'
import { listed } from './listed'

const chat = (id: string, more: Partial<Chat> = {}) => ({ id, projectId: null, archived: false, ...more }) as Chat
const project = (id: string, archived = false) => ({ id, archived }) as Project

test('what was put away is in no list, and a project takes its chats along', () => {
  const s = { chats: [chat('a'), chat('b', { archived: true }), chat('c', { projectId: 'p' }), chat('d', { projectId: 'q' })], projects: [project('p', true), project('q')] } as unknown as State
  const here = listed(s)
  expect(here.chats.map((c) => c.id)).toEqual(['a', 'd'])
  expect(here.projects.map((p) => p.id)).toEqual(['q'])
  // the same lists until something changes, or the screen would be drawn without end
  expect(listed({ ...s })).toBe(here)
  expect(listed({ ...s, chats: [chat('b')] }).chats.map((c) => c.id)).toEqual(['b'])
})
