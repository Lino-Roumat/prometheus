import { expect, test } from 'vitest'
import type { FileInfo } from '../types'
import { canChange, iconOf, isFile, itemOf, partsOf, whatIs } from './item'

const file = (name: string, more: Partial<FileInfo> = {}): FileInfo => ({ id: name, name, kind: 'text', size: 9, ...more })

test('a file is opened as what it holds', () => {
  const what = (f: FileInfo) => [whatIs(f), iconOf(f)]
  expect(what(file('roadmap.html'))).toEqual(['web', 'web'])
  expect(what(file('Act 1.MD'))).toEqual(['document', 'file'])
  expect(what(file('plan.mmd'))).toEqual(['diagram', 'diagram'])
  expect(what(file('sail.js'))).toEqual(['code', 'code'])
  expect(what(file('notes.txt'))).toEqual(['text', 'file'])
  expect(what(file('README'))).toEqual(['text', 'file'])
  expect(what(file('guide.pdf'))).toEqual(['pdf', 'file'])
  expect(what(file('all.zip', { inside: [1, 2] }))).toEqual(['zip', 'box'])
  expect(what(file('map.png', { kind: 'image' }))).toEqual(['picture', 'image'])
  const item = itemOf(file('roadmap.html'), '<h1>Plan</h1>')
  expect(item).toMatchObject({ id: 'file/roadmap.html', kind: 'web', name: 'roadmap.html', named: true })
  expect(isFile(item)).toBe(true)
})

test('only what is kept as it is can be changed', () => {
  expect(['a.html', 'a.txt', 'a'].map((n) => canChange(file(n)))).toEqual([true, true, true])
  expect([file('a.pdf'), file('a.zip', { inside: [1, 1] }), file('a.png', { kind: 'image' })].map(canChange)).toEqual([false, false, false])
})

test('a page is given the styles and scripts beside it that it names', () => {
  const page = file('index.html')
  const all = [page, file('look.css'), file('Game.js'), file('other.css'), file('notes.txt'), file('data.json')]
  const names = (content: string) => partsOf(page, content, all).map((f) => f.name)
  expect(names('<link rel=stylesheet href="./look.css"><script src="game.js"></script> notes.txt data.json')).toEqual(['look.css', 'Game.js'])
  expect(names('<h1>Alone</h1>')).toEqual([])
  expect(partsOf(file('a.md'), 'look.css', all)).toEqual([])
})
