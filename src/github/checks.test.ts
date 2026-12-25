import { expect, test } from 'vitest'
import { github } from '../text/github'

test('cancelled checks cannot look like passing tests', () => {
  expect(github.keep.tests(5, [], 0, ['Windows (cancelled)'])).toContain('cancelled')
  expect(github.steps.tests(5, 0, 0, 1)).not.toContain('all well')
  expect(github.keep.tests(5, [], 0)).toContain('All 5 went well')
})
