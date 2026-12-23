import { expect, test } from 'vitest'
import { newer } from './app'

test('knows which version is newer', () => {
  expect(newer('1.7.1', '1.7.0')).toBe(true)
  expect(newer('1.10.0', '1.9.9')).toBe(true)
  expect(newer('2.0.0', '1.9.9')).toBe(true)
  expect(newer('1.7.0', '1.7.0')).toBe(false)
  expect(newer('1.6.9', '1.7.0')).toBe(false)
})
