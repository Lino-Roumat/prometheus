import { expect, test } from 'vitest'
import { blocks } from './blocks'

test('paragraphs, headings and code are parts of their own', () => {
  const t = 'One\ntwo.\n\n# Title\n\n```js\na\n\nb\n```\n\nEnd'
  expect(blocks(t)).toEqual(['One\ntwo.\n\n', '# Title\n\n', '```js\na\n\nb\n```\n\n', 'End'])
})
test('lists with gaps, tables and formulas stay whole', () => {
  for (const t of ['1. a\n\n2. b\n\n   more\n\n3. c', '| a |\n| - |\n| b |', '$$\nx\n\ny\n$$', '- a\n\n- b']) expect(blocks(t)).toEqual([t])
})
test('nothing is ever lost', () => {
  const t = 'a\n\n````md\n```\nx\n```\n\n````\n\n$$x$$\n\nb\n\n> q\n\n[1]x\n'
  expect(blocks(t).join('')).toBe(t)
})
