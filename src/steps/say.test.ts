import { expect, test } from 'vitest'
import type { Message } from '../types'
import { told } from './say'

const m = (body: string, ...steps: [round: number, bodyAt: number][]) =>
  ({ body, steps: steps.map(([round, bodyAt]) => ({ round, bodyAt })) }) as unknown as Message

test('short words between steps are not part of the answer', () => {
  const t = told(m('I look.\n\nAnd again.\n\nIt is blue.', [1, 7], [1, 7], [2, 19]))
  expect([...t.before]).toEqual([[0, 'I look.'], [2, 'And again.']])
  expect(t.answer).toBe('It is blue.')
})
test('long words and code always stay in the answer', () => {
  const code = 'Here:\n```js a.js\n1\n```'
  expect(told(m(`${code}\n\nDone.`, [1, code.length])).answer).toBe(`${code}\n\nDone.`)
  const long = 'word '.repeat(80).trim()
  expect(told(m(`${long}\n\nDone.`, [1, long.length])).answer).toBe(`${long}\n\nDone.`)
})
test('without steps nothing changes', () => expect(told(m(' a ')).answer).toBe(' a '))
