import { expect, test } from 'vitest'
import type { Message } from '../types'
import { findItems } from './items'
import { fileName, wholePage } from './page'

let n = 0
const answer = (body: string) => ({ id: `m${n++}`, role: 'assistant', steps: [], body }) as unknown as Message
const file = (name: string, body: string, language = 'js') => answer('```' + `${language} ${name}\n${body}\n` + '```')
const items = (...m: Message[]) => findItems(m, null).items

test('the same name is a new version', () => {
  const found = items(file('a.js', 'one\n1'), file('b.js', 'x\ny'), file('./A.js', 'two\n2'))
  expect(found.map((i) => [i.name, i.versions.map((v) => v.content)])).toEqual([['A.js', ['one\n1', 'two\n2']], ['b.js', ['x\ny']]])
})

test('written again without a change is not a version', () => {
  const [a, b] = [file('a.js', 'one\n1'), file('a.js', 'one\n1')]
  const { items, places } = findItems([a, b], null)
  expect(items[0]!.versions).toHaveLength(1)
  expect(places.get(`${b.id}/0`)).toEqual({ item: items[0], version: 0 })
})

const page = (title: string, speed: number) => answer('```html\n<!doctype html>\n<title>' + title + `</title>\n<h1>Waves</h1>\n<canvas id="sea"></canvas>\n<script>\nconst speed = ${speed}\ndraw(speed)\n</script>\n` + '```')

test('a page whose title changed is still the same page', () => {
  expect(items(page('Waves', 1), page('Calmer waves', 2))).toMatchObject([{ name: 'Calmer waves', versions: [{}, {}] }])
})

test('different pages stay apart, and so do two files that look alike', () => {
  expect(items(page('Waves', 1), answer('```html\n<!doctype html><title>Clock</title>\n<p>12:00, the time now</p>\n```'))).toHaveLength(2)
  const body = 'uniform float t;\nvoid main() {\n  gl_Position = x;\n}'
  expect(items(file('water.vsh', body, 'glsl'), file('water.fsh', body, 'glsl'))).toHaveLength(2)
})

test('an unfinished piece is live only while its answer runs', () => {
  const m = answer('```js a.js\nlet x')
  expect(findItems([m], m.id).items[0]!.versions[0]).toMatchObject({ live: true, cut: false })
  expect(findItems([m], null).items[0]!.versions[0]).toMatchObject({ live: false, cut: true })
})

test('a page in several files is put together with the versions of its time', () => {
  const html = '<!doctype html>\n<link rel="stylesheet" href="style.css">\n<script src="./app.js" defer></script>\n<script src="other.js"></script>'
  const found = items(
    file('index.html', html, 'html'), file('style.css', 'p {\ncolor: red }', 'css'), file('app.js', 'let a = "</script>"\nrun()'),
    file('index.html', html + '\n<p>two</p>', 'html'), file('style.css', 'p {\ncolor: blue }', 'css'),
  )
  const index = found[0]!
  const page = (version: number) => wholePage(found, index, version).html
  expect(page(0)).toContain('color: red')
  expect(page(1)).toContain('color: blue')
  expect(page(1)).not.toContain('"</script>"')
  expect(page(1)).toContain('<script src="other.js">')
})

test('names for saved files', () => {
  const name = (m: Message) => fileName(items(m)[0]!, items(m)[0]!.name ?? 'Python code')
  expect(name(file('src/main.py', 'a\nb', 'python'))).toBe('main.py')
  expect(name(page('Waves: 1/2?', 1))).toBe('Waves 1 2.html')
  expect(name(answer('```markdown How it works\na\nb\n```'))).toBe('How it works.md')
  expect(name(answer('```python\n' + 'x = 1\n'.repeat(20) + '```'))).toBe('Python code.py')
  expect(name(file('con.js', 'a\nb'))).toBe('_con.js')
  expect(name(answer('```mermaid\npie title Pets: all\n"Cats" : 3\n```'))).toBe('Pets all.mmd')
})

test('a creation keeps its id through its versions, and other pieces around it don’t change it', () => {
  const one = answer('Look:\n\n```js a.js\nlet a\nlet b\n```\n\n```html Waves\n<p>\n1</p>\n```')
  const two = answer('```html Waves\n<p>\n2</p>\n```')
  const waves = items(one, two)[1]!
  expect(waves).toMatchObject({ id: `${one.id}/35`, versions: [{ ref: `${one.id}/35` }, { ref: `${two.id}/0` }] })
})
