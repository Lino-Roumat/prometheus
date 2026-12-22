import { expect, test } from 'vitest'
import { cite, named, siteOf } from './sources'

const sources = [1, 2, 3].map((n) => ({ n, title: `Page ${n}`, url: `https://www.site${n}.org/a` }))
const read = (text: string) => cite(text, sources).map((c) => (c.type === 'text' ? c.value : c.type === 'link' ? `<${c.url.slice(12, 17)}>` : ''))

test('numbers of sources become links', () => {
  expect(read('It rained [1]. A lot [2, 3]!')).toEqual(['It rained', '<site1>', '. A lot', '<site2>', '<site3>', '!'])
  expect(read('Both [1][2]')).toEqual(['Both', '<site1>', '<site2>'])
  expect(read('Fine 【3】')).toEqual(['Fine', '<site3>'])
})

test('other brackets stay as they are', () => {
  for (const t of ['list[0] and [7]', '[1, 9]', '[x]', 'plain']) expect(read(t)).toEqual([t])
})

test('only the sources that are named are listed, or all when none is', () => {
  expect(named('Yes [2].', sources).map((s) => s.n)).toEqual([2])
  expect(named('Use `a[1]` here.', sources)).toHaveLength(3)
  expect(siteOf(sources[0]!.url)).toBe('site1.org')
})
