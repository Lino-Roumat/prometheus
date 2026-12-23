// Every word on the screen lives in src/text, so that another language is only another set of files there.
// This finds words that were written straight into a page.
import { execSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { parseSync } from 'vite'

const files = execSync('git ls-files --cached --others --exclude-standard src', { encoding: 'utf8' }).split('\n')
const pages = files.filter((f) => /\.tsx?$/.test(f) && !/^src\/text\/|\.test\.ts$/.test(f) && existsSync(f))

/** Two letters, but not the start of an address such as https:// */
const LETTERS = /\p{L}{2}(?!\w*:\/\/)/u
/** How words for people look, unlike names in the code: a capital first. */
const SENTENCE = /^\s*\p{Lu}\p{Ll}+([ ,.…?!]|$)/u
/** What a page shows as it is. */
const SHOWN = new Set(['title', 'label', 'about', 'alt', 'placeholder', 'yes', 'hint', 'aria-label'])

const found = []
function look(node, file, words) {
  if (Array.isArray(node)) return node.forEach((n) => look(n, file, words))
  if (!node || typeof node.type !== 'string') return
  const say = (what) => found.push(`${file}:${words.slice(0, node.start).split('\n').length} says "${what.trim()}"`)
  if (node.type === 'ImportDeclaration') return
  // names of keys, such as e.key === 'Escape'
  if (node.type === 'BinaryExpression' && node.right.type === 'Literal') return look(node.left, file, words)
  if (node.type === 'JSXText' && LETTERS.test(node.value)) say(node.value)
  if (node.type === 'JSXAttribute' && node.value?.type === 'Literal') {
    if (SHOWN.has(node.name.name) && LETTERS.test(node.value.value)) say(node.value.value)
    return
  }
  if (node.type === 'Literal' && typeof node.value === 'string' && SENTENCE.test(node.value)) say(node.value)
  if (node.type === 'TemplateElement' && SENTENCE.test(node.value.raw)) say(node.value.raw)
  for (const key in node) if (key !== 'type') look(node[key], file, words)
}
for (const f of pages) {
  const words = readFileSync(f, 'utf8')
  look(parseSync(f, words).program, f, words)
}
for (const line of found) console.error(`${line}, which belongs in src/text`)
process.exit(found.length ? 1 : 0)
