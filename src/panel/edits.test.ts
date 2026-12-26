import { expect, test } from 'vitest'
import { changed, swapsOf } from './edits'

const one = (find: string, put: string) => `<<<<<<< SEARCH\n${find}\n=======\n${put}\n>>>>>>> REPLACE`
const after = (content: string, edit: string) => changed(content, swapsOf(edit, true)!)
const PAGE = '<style>\n  p { color: red }\n</style>\n<body>\n  <p>One</p>\n  <button>Go</button>\n\n  <p>Two</p>\n</body>'

test('only the lines that are named become different', () => {
  expect(after(PAGE, one('  p { color: red }', '  p { color: blue }'))).toBe(PAGE.replace('red', 'blue'))
  expect(after(PAGE, `${one('  <p>One</p>', '  <p>1</p>')}\n${one('  <p>Two</p>', '  <p>2</p>\n  <p>3</p>')}`)).toBe(PAGE.replace('One', '1').replace('Two</p>', '2</p>\n  <p>3</p>'))
  expect(after(PAGE, one('  <button>Go</button>\n\n  <p>Two</p>', ''))).toBe(PAGE.replace('  <button>Go</button>\n\n  <p>Two</p>\n', ''))
})

test('blank lines and how far lines are indented don’t matter, and stay as they are there', () => {
  expect(after(PAGE, one('<button>Go</button>\n<p>Two</p>', '<button>Start</button>\n<p>\n  Two\n</p>'))).toBe(PAGE.replace('  <button>Go</button>\n\n  <p>Two</p>', '  <button>Start</button>\n  <p>\n    Two\n  </p>'))
  expect(after(PAGE, one('        <p>One</p>', '        <p>\n          1\n        </p>'))).toBe(PAGE.replace('<p>One</p>', '<p>\n    1\n  </p>'))
})

test('a part of a line', () => {
  expect(after(PAGE, one('color: red', 'color: blue'))).toBe(PAGE.replace('red', 'blue'))
})

test('nothing is guessed', () => {
  expect(after(PAGE, one('  <p>Three</p>', '  <p>3</p>'))).toBeNull()
  expect(after('a\nb\na', one('a', 'c'))).toBeNull()
  expect(after('a\nb\n  a', one('  a', '  c'))).toBe('a\nb\n  c')
  expect(after(PAGE, one('', 'x'))).toBeNull()
  expect(after(PAGE, one('  <p>One</p>', '  <p>1</p>\n  <!-- ... rest of the page stays the same -->'))).toBeNull()
  // one of two fits, and half a change could break it
  expect(after(PAGE, `${one('  <p>One</p>', '  <p>1</p>')}\n${one('  <p>Three</p>', '  <p>3</p>')}`)).toBeNull()
})

test('a change that is there already changes nothing', () => {
  expect(after(PAGE.replace('One', '1'), one('  <p>One</p>', '  <p>1</p>'))).toBe(PAGE.replace('One', '1'))
})

test('the marks as models write them', () => {
  expect(swapsOf('<<<<<<< SEARCH\na\n=======\nb', true)).toEqual([{ find: 'a', put: 'b' }])
  expect(swapsOf('<<<<<< ORIGINAL\na\n======\nb\n>>>>>> UPDATED\n\n<<<<<< ORIGINAL\nc\n======\nd\n>>>>>> UPDATED', true)).toEqual([{ find: 'a', put: 'b' }, { find: 'c', put: 'd' }])
  expect(swapsOf('<<<<<<< HEAD\na\n=======\nb\n>>>>>>> main', true)).toBeNull()
  expect(swapsOf('a\n=======\nb', true)).toBeNull()
  // it can't be known yet
  expect(['', '<', '<<<<<<<', '<<<<<<< SEAR'].map((s) => swapsOf(s, false))).toEqual([[], [], [], []])
  expect(swapsOf('<!doctype', false)).toBeNull()
})

test('the mark that ends a linked file is not a part of it', () => {
  const swaps = swapsOf('<<<<<<< SEARCH\n<p>one</p>\n</file>\n\n=======\n<p>two</p>\n</file>\n>>>>>>> REPLACE', true)!
  expect(changed('<h1>Hi</h1>\n<p>one</p>', swaps)).toBe('<h1>Hi</h1>\n<p>two</p>')
  // in a file that really holds one it stays
  expect(swapsOf('<<<<<<< SEARCH\n<file a="1">\n</file>\n=======\nx\n>>>>>>> REPLACE', true)![0]!.find).toBe('<file a="1">\n</file>')
})
