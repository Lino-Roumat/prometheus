import { expect, test } from 'vitest'
import { asPointed, nameOf, partOf, readParts, selected, withParts, type Pointed } from './pointed'

const PAGE = '<h1>Lights</h1>\n  <button class="btn" id="go">Go</button>\n  <button class="btn">Stop</button>\n<ul></ul>\n<script>\nlist.append(row("Red lamp"))\n</script>'
const pointed = (tag: string, html: string, words = ''): Pointed => ({ tag, html, words, at: null })

test('the lines it comes from are found again', () => {
  const code = (p: Pointed, drawn = false) => partOf(PAGE, p, drawn).code
  expect(code(pointed('button', '<button class="btn" id="go" disabled="">Go</button>', 'Go'))).toBe('  <button class="btn" id="go">Go</button>')
  // the same tag twice, so its words tell which one
  expect(code(pointed('button', '<button class="btn on">Stop</button>', 'Stop'))).toBe('  <button class="btn">Stop</button>')
  expect(code(pointed('li', '<li class="row">Red lamp</li>', 'Red lamp'))).toBe('list.append(row("Red lamp"))')
  expect(code(pointed('li', '<li class="row">Blue lamp</li>', 'Blue lamp'))).toBe('<li class="row">Blue lamp</li>')
  expect(code(pointed('text', '<text x="1">Login</text>', 'Login'), true)).toBe('Login')
  expect(partOf(PAGE, pointed('body', '<body>…</body>', 'Lights Go'), false)).toEqual({ name: 'The whole page', code: '' })
})

test('what things are called', () => {
  expect(nameOf(pointed('button', '', 'Go'))).toBe('The button “Go”')
  expect(nameOf(pointed('svg', ''))).toBe('A picture')
  expect(nameOf(pointed('section', '', 'word '.repeat(30).trim()))).toBe('The part “word word word word word word word word…”')
  expect(nameOf({ ...pointed('canvas', ''), at: [120, 80, 800, 600] })).toBe('A place in the picture, 120 from the left and 80 from the top (it is 800 wide and 600 high)')
})

test('only the right shape is believed', () => {
  for (const wrong of [undefined, 1, 'x', {}, [1], [{}], [{ tag: 'p', words: 'a', html: 5, at: null }], [{ tag: 'p', words: 'a', html: '', at: [1, 2] }], Array(9).fill(pointed('p', ''))]) expect(asPointed(wrong)).toBeNull()
  expect(asPointed([])).toEqual([])
  expect(asPointed([pointed('p', 'x'.repeat(9999), 'a\n```b')])).toMatchObject([{ words: 'a b', html: 'x'.repeat(1201) }])
})

test('what was pointed at travels in the question and is found in it again', () => {
  const parts = [{ name: 'The button “Go”', code: '<button>Go</button>' }, { name: 'The whole page', code: '' }, selected('', '\nSome\n```js\ncode\n```\n', true)]
  const body = withParts(' Make it blue\n\nand big ', parts, 'Lights')
  expect(body).toContain('Make it blue\n\nand big\n\n```part The button “Go” in “Lights”\n<button>Go</button>\n```\n\n```part The whole page in “Lights”\n```\n\n````part The words “Some js code” in “Lights”\nSome\n```js')
  // or a small model changes everything that looks alike
  expect(body.endsWith('````\n\nChange nothing else.')).toBe(true)
  const read = readParts(body)
  expect(read.words).toBe('Make it blue\n\nand big')
  expect(read.parts.map((p) => p.code)).toEqual(['<button>Go</button>', '', 'Some\n```js\ncode\n```'])
  expect(read.words + read.rest).toBe(body)
  for (const plain of ['Make it blue', 'Look:\n\n```js\na\n```', '', '```part of it', 'Blue.\nChange nothing else.'])
    expect(readParts(plain)).toEqual({ words: plain, parts: [], rest: '' })
})

test('a file of the project is named, also when nothing in it was pointed at', () => {
  const body = withParts('Add an act 3', [], 'road "map".html', true)
  expect(body).toContain('Add an act 3\n\n```part The project’s file')
  expect(body).toContain('map')
  expect(readParts(body)).toMatchObject({ words: 'Add an act 3', parts: [{ code: '' }] })
  expect(withParts('Add an act 3', [], 'Lights')).toBe('Add an act 3')
})

test('selected words bring the whole lines they are in, as they are written there', () => {
  const doc = '# The *story*\n\n- **Ada**, 14, who\n- **The keeper**, see [here](https://a.org)\n\nThe sea freezes. The sea melts.\n'
  const code = (words: string) => selected(doc, words, true).code
  expect(selected(doc, 'The keeper, see here', true)).toEqual({ name: 'The words “The keeper, see here”', code: '- **The keeper**, see [here](https://a.org)' })
  expect(code('Ada, 14, who\nThe keeper')).toBe('- **Ada**, 14, who\n- **The keeper**, see [here](https://a.org)')
  expect(code('sea freezes')).toBe('The sea freezes. The sea melts.')
  expect(code('The story')).toBe('# The *story*')
  // several places
  expect(code('The sea')).toBe('The sea')
  expect(selected('let a = 1\n  let a_b = a * 2\n', 'a_b = a', false).code).toBe('  let a_b = a * 2')
})
