import { expect, test } from 'vitest'
import type { Held } from '../links/types'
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

const change = (name: string, ...swaps: [string, string][]) => '```html' + `${name}\n${swaps.map(([find, put]) => `<<<<<<< SEARCH\n${find}\n=======\n${put}\n>>>>>>> REPLACE`).join('\n')}\n` + '```'

test('a change makes a new version of all of it, and the id stays the same', () => {
  const one = page('Waves', 1)
  const two = answer(change(' Waves', ['const speed = 1', 'const speed = 2']))
  const { items, places, answers } = findItems([one, two], null)
  expect(items).toHaveLength(1)
  expect(items[0]).toMatchObject({ id: `${one.id}/0`, name: 'Waves', versions: [{}, { ref: `${two.id}/0`, messageId: two.id }], missed: false, changing: false })
  expect(items[0]!.versions[1]!.content).toBe(items[0]!.versions[0]!.content.replace('speed = 1', 'speed = 2'))
  expect(places.get(`${two.id}/0`)).toMatchObject({ version: 1 })
  expect(answers.get(two.id)).toEqual([{ type: 'card', ref: `${two.id}/0` }])
  // the title is one of the things that can change
  expect(findItems([one, answer(change('', ['<title>Waves</title>', '<title>Sea</title>']))], null).items).toMatchObject([{ name: 'Sea' }])
})

test('a change goes to what its words are in, whatever it is called', () => {
  const clock = answer('```html\n<!doctype html><title>Clock</title>\n<p>12:00, the time now</p>\n```')
  for (const name of ['', ' index.html', ' Clock']) expect(items(page('Waves', 1), clock, answer(change(name, ['const speed = 1', 'const speed = 3']))).map((i) => i.versions.length)).toEqual([2, 1])
})

test('several changes in one answer go in together or not at all', () => {
  const [a, b] = [change('', ['const speed = 1', 'const speed = 2']), change('', ['<h1>Waves</h1>', '<h1>Sea</h1>'])]
  const both = items(page('Waves', 1), answer(`${a}\n\nAnd:\n\n${b}`))[0]!
  expect(both.versions).toHaveLength(2)
  expect(both.versions[1]!.content).toMatch(/<h1>Sea[^]*speed = 2/)
  const m = answer(`${a}\n\nAnd:\n\n${b}\n\n${b}`)
  expect(findItems([page('Waves', 1), m], null).answers.get(m.id)).toMatchObject([{ type: 'card', ref: `${m.id}/0` }, { type: 'text' }])
  const half = findItems([page('Waves', 1), answer(`${a}\n\n${change('', ['<h1>Lakes</h1>', '<h1>Sea</h1>'])}`)], null)
  expect(half.items[0]).toMatchObject({ versions: [{}], missed: true })
  expect([...half.places.values()].map((p) => p.change)).toEqual([undefined, 'missed', 'missed'])
  // all of it written again helps
  expect(items(page('Waves', 1), answer(change('', ['x', 'y'])), page('Waves', 5))[0]).toMatchObject({ versions: [{}, {}], missed: false })
})

test('while a change is written, what is there stays', () => {
  const one = page('Waves', 1)
  for (const words of ['```html Waves', '```html Waves\n<<<', '```html Waves\n<<<<<<< SEARCH\nconst speed', change(' Waves', ['const speed = 1', 'const speed = 2'])]) {
    const m = answer(words)
    const { items, places } = findItems([one, m], m.id)
    expect(items, words).toMatchObject([{ changing: true, versions: [{ live: false }] }])
    expect(places.get(`${m.id}/0`)!.change).toBe('live')
  }
  const m = answer('```html Waves\n<<<<<<< SEARCH\nconst speed')
  expect(findItems([one, m], null)).toMatchObject({ items: [{ changing: false, missed: false, versions: [{}] }] })
})

test('a change whose last marks were left out goes in, unless its answer broke off', () => {
  const one = page('Waves', 1)
  const words = '```html\n<<<<<<< SEARCH\nconst speed = 1\n=======\nconst speed = 2'
  const versions = (body: string, state: string, problem: unknown = null) => items(one, { ...answer(body), state, problem } as Message)[0]!.versions.length
  expect([versions(words, 'done'), versions(words, 'stopped'), versions(words, 'done', { code: 'cut_short' })]).toEqual([2, 1, 1])
  // what goes there was never said
  expect([versions(words.split('\n=')[0]!, 'done'), versions(`${words.split('\n=')[0]}\n>>>>>>> REPLACE\n\`\`\``, 'done')]).toEqual([1, 1])
})

test('a change to something that isn’t here is shown as it is', () => {
  const m = answer(change('', ['a', 'b']))
  expect(findItems([m], null)).toMatchObject({ items: [] })
  expect(findItems([m], null).answers.get(m.id)).toMatchObject([{ type: 'text', text: m.body }])
})

test('the preview resolves scripts and styles from the page folder regardless of listing order', () => {
  const html = '<!doctype html>\n<link rel="stylesheet" href="../styles/main.css?v=2">\n<script src="./js/../app.js#start"></script>'
  const index = file('shop/index.html', html, 'html')
  const shop = file('shop/app.js', 'startShop()\nready()')
  const admin = file('admin/app.js', 'startAdmin()\nready()')
  for (const pair of [[admin, shop], [shop, admin]]) {
    const found = items(index, ...pair, file('admin/main.css', 'p {\ncolor: red}', 'css'), file('styles/main.css', 'p {\ncolor: blue}', 'css'))
    const preview = wholePage(found, found[0]!, 0).html
    expect(preview).toContain('startShop()')
    expect(preview).toContain('color: blue')
    expect(preview).not.toMatch(/startAdmin|color: red/)
  }
})

test('old pages never borrow scripts from another folder or a future version', () => {
  const html = '<!doctype html>\n<script src="./app.js"></script>\n<script src="/shared.js"></script>'
  const found = items(file('shop/index.html', html, 'html'), file('admin/app.js', 'wrong()\nready()'), file('shared.js', 'shared()\nready()'),
    file('shop/index.html', html + '\n<p>New</p>', 'html'), file('shop/app.js', 'right()\nready()'))
  const old = wholePage(found, found[0]!, 0).html
  expect(old).toContain('shared()')
  expect(old).not.toMatch(/wrong\(\)|right\(\)/)
  expect(wholePage(found, found[0]!, 1).html).toContain('right()')
})

test('ambiguous and remote references do not run a local script', () => {
  const html = '<!doctype html>\n<script src="app.js"></script>\n<script src="https://example.org/lib.js"></script>'
  const found = items(file('index.html', html, 'html'), file('app.js', 'first()\nready()'), file('js/../app.js', 'second()\nready()'),
    file('lib.js', 'localLib()\nready()'))
  expect(wholePage(found, found[0]!, 0).html).not.toMatch(/first\(\)|second\(\)|localLib\(\)/)
})

const at = (m: Message, createdAt: number) => ({ ...m, createdAt })
const held = (creation: string, file: string, content: string, when: number, more: Partial<Held> = {}): Held =>
  ({ file, creation, name: 'Waves', kind: 'web', language: 'html', content, at: when, message: null, chat: 'other', changed: true, gone: false, ...more })
const swapped = (from: string, to: string) => answer('```html Waves\n<<<<<<< SEARCH\n' + from + '\n=======\n' + to + '\n>>>>>>> REPLACE\n```')

test('a change made in another chat is a version between those of the answers', () => {
  const [a, b] = [at(page('Waves', 1), 10), at(swapped('const speed = 2', 'const speed = 3'), 30)]
  const id = `${a.id}/0`
  const now = findItems([a], null).items[0]!.versions[0]!.content.replace('speed = 1', 'speed = 2')
  const { items, places } = findItems([a, b], null, [held(id, 'f', now, 20)])
  expect(items).toHaveLength(1)
  expect(items[0]).toMatchObject({ id, versions: [{ messageId: a.id }, { ref: 'file/f', messageId: '' }, { messageId: b.id }] })
  expect(items[0]!.versions[2]!.content).toContain('speed = 3')
  expect(places.get('file/f')).toMatchObject({ version: 1 })
  // one that came after the last answer is the newest
  expect(findItems([a], null, [held(id, 'f', now, 20)]).items[0]!.versions.at(-1)!.content).toBe(now)
})

test('something linked is shown as it is, and becomes one of its own when this chat changes it', () => {
  const question = { id: 'q', role: 'user', steps: [], body: 'Faster', createdAt: 5 } as unknown as Message
  const link = held('x/0', 'f', '<h1>Waves</h1>\n<p>slow</p>\n', 1, { message: 'q', changed: false })
  const [same] = findItems([question], null, [link]).items
  expect(same).toMatchObject({ id: 'x/0', name: 'Waves', versions: [{ ref: 'file/f' }] })
  const b = at(swapped('<p>slow</p>', '<p>fast</p>'), 6)
  const [own] = findItems([question, b], null, [link]).items
  expect(own).toMatchObject({ id: `${b.id}/0`, versions: [{ ref: 'file/f' }, { content: '<h1>Waves</h1>\n<p>fast</p>\n' }] })
})

test('opening the same thing again is not a new version', () => {
  const [a, b] = [at(answer('One moment'), 1), at(answer('Again'), 2)]
  const all = [held('x/0', 'f', 'same', 1, { message: a.id, changed: false }), held('x/0', 'g', 'same', 2, { message: b.id, changed: false })]
  const { items, places } = findItems([a, b], null, all)
  expect(items[0]!.versions).toHaveLength(1)
  expect(places.get('file/g')).toEqual({ item: items[0], version: 0 })
})
