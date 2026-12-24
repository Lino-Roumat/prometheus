import { expect, test, vi } from 'vitest'
import { version } from '../../package.json'
import { since } from './state'
import { tours, type Tour } from './tours'

vi.mock('../host', () => ({}))

test('this version has a tour, and a tour is short', () => {
  expect(tours[0]!.version, 'How to add one: ARCHITECTURE.md, "The tour of a version"').toBe(version)
  // older ones were seen long ago
  expect(tours.length).toBeLessThanOrEqual(3)
  for (const { version, stops } of tours) {
    expect(stops.length, version).toBeGreaterThan(0)
    expect(stops.length, version).toBeLessThanOrEqual(5)
    for (const { words: [title, about], at, picture } of stops) {
      expect(title.length, title).toBeLessThanOrEqual(40)
      expect(about.length, title).toBeLessThanOrEqual(180)
      // it points at something or shows something
      expect(!!at || !!picture, title).toBe(true)
    }
  }
})

test('whoever skipped versions sees the tour of each one, the newest first', () => {
  const all = ['1.10.0', '1.9.1', '1.9.0'].map((version): Tour => ({ version, stops: [] }))
  const seen = (version?: string) => since(version, all).map((t) => t.version)
  expect(seen('1.9.0')).toEqual(['1.10.0', '1.9.1'])
  expect(seen('1.10.0')).toEqual([])
  expect(seen()).toHaveLength(3)
  expect(since(undefined)).toEqual(tours)
})
