import { expect, test } from 'vitest'
import { findPieces, type Piece } from './find'

const pieces = (text: string) => findPieces(text).filter((p): p is Piece => p.type === 'piece')
const first = (text: string) => pieces(text)[0]
const long = (n: number) => Array.from({ length: n }, (_, i) => `line ${i};`).join('\n')

test('a named file is a piece, however short', () => {
  expect(findPieces('Here:\n\n```glsl water.glsl\nfloat a;\nfloat b;\n```\n\nDone.')).toEqual([
    { type: 'text', text: 'Here:\n\n' },
    { type: 'piece', kind: 'code', name: 'water.glsl', named: true, language: 'glsl', content: 'float a;\nfloat b;', swaps: null, closed: true, at: 7 },
    { type: 'text', text: '\nDone.' },
  ])
})

test('the ways models name a file', () => {
  const body = '\na\nb\n```'
  for (const open of ['```python main.py', '```python:main.py', '```main.py', '```python title="main.py"', '```python filename=main.py', '``` python main.py', '**main.py**\n```python', '### `main.py`:\n\n```python', '```python\n# main.py']) {
    expect(first(open + body), open).toMatchObject({ name: 'main.py', kind: 'code', named: true })
  }
  expect(first('```js src/app/main.js\na\nb\n```')!.name).toBe('src/app/main.js')
  expect(first('```python {1,3} showLineNumbers\na\nb\n```')).toBeUndefined()
})

test('short examples, commands and fragments stay in the answer', () => {
  expect(pieces('```python\nprint(1)\n```')).toEqual([])
  expect(pieces('```bash\n' + long(40) + '\n```')).toEqual([])
  expect(pieces('```html\n<b>bold</b>\n```')).toEqual([])
  expect(pieces('```js app.js\nlet a = 1\n// ... rest of the code stays the same\n```')).toEqual([])
  expect(findPieces('```python\nprint(1)\n```')).toEqual([{ type: 'text', text: '```python\nprint(1)\n```' }])
})

test('spreading a list is not a fragment', () => {
  expect(first('```js app.js\nlet a = [\n  ...b,\n]\n```')).toBeDefined()
})

test('long code without a name is a piece', () => {
  expect(first('```python\n' + long(20) + '\n```')).toMatchObject({ kind: 'code', name: null, named: false })
})

test('web pages take their own title', () => {
  expect(first('```html\n<!DOCTYPE html>\n<title>Waves &amp; wind</title>\n<p>x</p>\n```')).toMatchObject({ kind: 'web', name: 'Waves & wind', named: false })
  expect(first('```html Wave playground\n<p>\nx</p>\n```')).toMatchObject({ kind: 'web', name: 'Wave playground', named: true })
  expect(first('```svg\n<svg viewBox="0 0 1 1"></svg>\n```')).toMatchObject({ kind: 'web' })
})

test('a name above the content is not a part of it', () => {
  const page = '<!doctype html>\n<title>My tasks</title>\n<body></body>'
  expect(pieces(`\`\`\`html\nindex.html\n${page}\n\`\`\``)).toMatchObject([{ name: 'My tasks', named: false, content: page }])
  expect(pieces(`\`\`\`html index.html\n${page}\n\`\`\``)).toMatchObject([{ name: 'My tasks', content: page }])
  expect(pieces(`\`\`\`html tasks.html\n${page}\n\`\`\``)).toMatchObject([{ name: 'tasks.html', named: true }])
  expect(pieces('```python\nmain.py\nprint(1)\nprint(2)\n```')).toMatchObject([{ name: 'main.py', content: 'print(1)\nprint(2)' }])
  // not the name of this file
  expect(pieces('```python words.txt\nnotes.txt\nother\n```')).toMatchObject([{ content: 'notes.txt\nother' }])
})

test('a document keeps the code blocks inside it', () => {
  const doc = '# Guide\n\nRun:\n\n```bash\nnpm start\n```\n\nThen look.\n\nEnd.'
  const found = findPieces('```markdown How it works\n' + doc + '\n```\nBye')
  expect(found).toMatchObject([{ kind: 'document', name: 'How it works', content: doc, closed: true }, { type: 'text', text: 'Bye' }])
})

test('while it is being written', () => {
  expect(first('```html Page\n<p>')).toMatchObject({ kind: 'web', closed: false, content: '<p>' })
  expect(first('```glsl water.glsl')).toMatchObject({ closed: false, content: '' })
  expect(first('```glsl a.glsl\nx\n``')).toMatchObject({ closed: false })
})

test('nothing in an answer is lost', () => {
  const text = 'One\n\n```js\na\n```\n\n~~~python x.py\nb\nc\n~~~\nTwo\n````md\n```\nq\n```\n````\n'
  const back = findPieces(text).map((p) => (p.type === 'text' ? p.text : p.content)).join('')
  for (const word of ['One', 'a', 'b\nc', 'Two', 'q']) expect(back).toContain(word)
})

test('a component that can stand alone runs, others are code', () => {
  const app = "import { useState } from 'react'\n\nexport default function App() {\n  const [n, setN] = useState(0)\n  return (\n    <b>{n}</b>\n  )\n}"
  expect(first('```jsx\n' + app + '\n```')).toMatchObject({ kind: 'web', language: 'jsx' })
  expect(first('```javascript App.js\n' + app + '\n```')).toMatchObject({ kind: 'web', language: 'jsx' })
  expect(first('```jsx App.jsx\n' + app.replace("'react'", "'./state'") + '\n```')).toMatchObject({ kind: 'code' })
  expect(first('```tsx Row.tsx\nconst Row = () => <p />\nexport { Row }\n```')).toMatchObject({ kind: 'code' })
  expect(pieces('```jsx\nexport default () => <b />\n```')).toEqual([])
})

test('diagrams, however short', () => {
  expect(first('```mermaid\ngraph TD\nA-->B\n```')).toMatchObject({ kind: 'diagram', name: null })
  expect(first('```mermaid\n---\ntitle: Water cycle\n---\ngraph TD\nA-->B\n```')).toMatchObject({ name: 'Water cycle' })
  expect(first('```mermaid How rain falls\ngraph TD\nA-->B\n```')).toMatchObject({ closed: true, name: 'How rain falls' })
})
