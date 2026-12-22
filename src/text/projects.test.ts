import { expect, test } from 'vitest'
import { projects, when } from './projects'

test('days are said the way people say them', () => {
  const now = new Date(2026, 11, 22, 0, 30).getTime()
  const on = (d: number, h = 23) => when(new Date(2026, 11, d, h).getTime(), now)
  expect([on(22, 0), on(21), on(18), on(15), on(5)]).toEqual(['Today', 'Yesterday', 'Friday', 'Last week', '2 weeks ago'])
  expect(when(new Date(2026, 5, 3).getTime(), now)).toBe('June 3, 2026')
})

test('what was not read is said, and nothing else', () => {
  expect(projects.left({ partial: 2, pictures: 0 })).not.toContain('picture')
  expect(projects.left({ partial: 0, pictures: 1 })).toBe('1 picture in the project could not be shown to this model.')
  expect(projects.has(1, 0)).toBe('1 chat')
})
