import { expect, test } from 'vitest'
import { cite, named, pages, siteOf, withSources } from './sources'

const known = [1, 2, 3, 14].map((n) => ({ n, title: `Page ${n}`, url: `https://www.site${n}.org/a` }))
const read = (text: string) => cite(text, known).map((c) => (c.type === 'text' ? c.value : c.type === 'link' ? `<${siteOf(c.url)}>` : ''))

test('numbers of sources become links', () => {
  expect(read('It rained [1]. A lot [2, 3]!')).toEqual(['It rained', '<site1.org>', '. A lot', '<site2.org>', '<site3.org>', '!'])
  expect(read('Both [1][14]')).toEqual(['Both', '<site1.org>', '<site14.org>'])
  expect(read('Fine 【3】')).toEqual(['Fine', '<site3.org>'])
})

test('other brackets stay as they are', () => {
  for (const t of ['list[0] and [7]', '[1, 9]', '[x]', 'plain']) expect(read(t)).toEqual([t])
})

test('the sources an answer names are listed, or else all that were found for it', () => {
  const list = (body: string, own = known.slice(0, 2)) => named(body, known, own).map((s) => s.n)
  expect(list('Yes [14], and [2].')).toEqual([2, 14])
  expect(list('Use `a[3]` here.\n```js\nb[3]\n```')).toEqual([1, 2])
  expect(list('```markdown Trip.md\nBy train [3].\n```')).toEqual([3])
  expect(list('Nothing [9].', [])).toEqual([])
})

test('a copied answer brings its sources along', () => {
  expect(withSources('Yes [14].\n', known.slice(3))).toBe('Yes [14].\n\n[14] Page 14: https://www.site14.org/a')
  expect(withSources('Hi', [])).toBe('Hi')
})

test('a page found twice is listed once', () => {
  expect(pages([{ what: 'a', sources: known }, { what: 'b', sources: known.slice(1) }])).toHaveLength(4)
})
