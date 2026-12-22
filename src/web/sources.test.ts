import { expect, test } from 'vitest'
import { cite, named, pages, siteOf, withSources } from './sources'

const known = [1, 2, 3, 14].map((n) => ({ n, title: `Page ${n}`, url: `https://www.site${n}.org/a` }))
const all = known.map((s) => ({ ...s, label: s.n }))
const read = (text: string) => cite(text, all).map((c) => (c.type === 'text' ? c.value : c.type === 'link' ? `<${siteOf(c.url)}>` : ''))

test('numbers of sources become links', () => {
  expect(read('It rained [1]. A lot [2, 3]!')).toEqual(['It rained', '<site1.org>', '. A lot', '<site2.org>', '<site3.org>', '!'])
  expect(read('Both [1][14]')).toEqual(['Both', '<site1.org>', '<site14.org>'])
  expect(read('Fine 【3】')).toEqual(['Fine', '<site3.org>'])
})

test('other brackets stay as they are', () => {
  for (const t of ['list[0] and [7]', '[1, 9]', '[x]', 'plain']) expect(read(t)).toEqual([t])
})

test('sources are listed in the order they are named', () => {
  expect(named('Yes [14], and [2].', known, []).map((s) => [s.n, s.label])).toEqual([[14, 1], [2, 2]])
  expect(named('Use `a[1]` here.', known, known.slice(0, 2))).toHaveLength(2)
  expect(named('Nothing [1].', [], [])).toEqual([])
})

test('a copied answer brings its sources along', () => {
  const body = 'Yes [14], `a[14]`, no [9].'
  expect(withSources(body, named(body, known, []))).toBe('Yes [1], `a[14]`, no [9].\n\n[1] Page 14: https://www.site14.org/a')
  expect(withSources('Hi', [])).toBe('Hi')
})

test('a page found twice is listed once', () => {
  expect(pages([{ what: 'a', sources: known }, { what: 'b', sources: known.slice(1) }])).toHaveLength(4)
})
