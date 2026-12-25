// Finds the files, documents and web pages inside an answer. Nothing about them is saved apart:
// the answer's own words are the only copy.

import { FRAGMENT, swapsOf, type Swap } from './edits'
import { isComponent } from './libraries'

/** `web` is anything that runs: pages, apps, games, drawings. */
export type Kind = 'web' | 'diagram' | 'code' | 'document'

export interface Piece {
  type: 'piece'
  kind: Kind
  /** As the model named it. Null when nothing names it. */
  name: string | null
  /** True when the model gave the name itself, false when it was read from the content. */
  named: boolean
  language: string
  content: string
  /** When it only changes something from before, what it changes. */
  swaps: Swap[] | null
  /** False while its end has not been written. */
  closed: boolean
  /** Where it begins in the answer. What a creation keeps is found by this, so it must never change. */
  at: number
}
export type Part = { type: 'text'; text: string } | Piece

/** An unnamed block shorter than this stays in the answer. */
const LONG = 15
/** Commands and output are read in place, however long. */
const IN_PLACE = new Set(['', 'text', 'txt', 'plaintext', 'console', 'output', 'log', 'diff', 'bash', 'sh', 'shell', 'cmd', 'bat', 'powershell', 'ps1'])
const FILE = /[\w()@+-][\w./\\()@+ -]*\.[a-z][a-z0-9]{0,9}/i
const ONLY_FILE = /^[\w()@+-][\w./\\()@+-]*\.[a-z][a-z0-9]{0,9}$/i

const extension = (name: string) => /\.([a-z0-9]+)$/i.exec(name)?.[1]?.toLowerCase() ?? ''

/** "glsl water.glsl", "python:main.py", 'html title="Wave playground"', "markdown How waves work" */
function readInfo(info: string): { language: string; name: string | null } {
  const [, first = '', rest = ''] = /^\{?\.?([^\s:{}]*)[:\s]?\s*(.*?)\}?$/.exec(info.trim()) ?? []
  const said = /(?:title|file|filename|name|path)\s*=\s*(?:"([^"]+)"|'([^']+)'|(\S+))/i.exec(rest)
  let language = first.toLowerCase()
  let name = said ? (said[1] ?? said[2] ?? said[3])! : rest.replace(/^["'`]|["'`]$/g, '').trim()
  // "```water.glsl" has no language at all
  if (!name && ONLY_FILE.test(first)) [name, language] = [first, extension(first)]
  const titled = /^(html?|svg|md|markdown|mermaid|mmd|jsx|tsx)$/.test(language)
  if (!said && !titled) name = FILE.exec(name)?.[0] ?? ''
  // "{1,3}" and "showLineNumbers" are settings some models copy from other tools
  if (/^[{[(]|=/.test(name)) name = ''
  return { language, name: name || null }
}

/** A line that holds nothing but a file name, like "**water.glsl**:" */
function nameAbove(text: string): string | null {
  const line = text.trimEnd().split('\n').pop()!.trim()
  const bare = line.replace(/^(?:#+|\d+[.)]|[-*])\s+/, '').replace(/^(?:file|filename)\s*:\s*/i, '').replace(/^[*_`]+|[*_`:]+$/g, '')
  return ONLY_FILE.test(bare) ? bare : null
}

/** A first line like "// water.glsl" */
function nameInside(content: string): string | null {
  const line = content.split('\n', 1)[0]!.trim()
  const said = /^(?:\/\/|#|--|;|<!--|\/\*)\s*(?:file(?:name)?\s*:\s*)?(\S+?)\s*(?:-->|\*\/)?$/i.exec(line)?.[1]
  return said && ONLY_FILE.test(said) ? said : null
}

const SHORT: Record<string, string> = { htm: 'html', markdown: 'md', python: 'py', javascript: 'js', typescript: 'ts', rust: 'rs', csharp: 'cs', mmd: 'mermaid' }
const short = (language: string) => SHORT[language] ?? language
/** Small models put the name on a line of its own above the content, where it would show on the page. */
function nameOnTop(language: string, content: string): string | null {
  const line = content.split('\n', 1)[0]!.trim()
  return ONLY_FILE.test(line) && short(extension(line)) === short(language) ? line : null
}
/** Names that say nothing about what a page is. */
const ANY_PAGE = /^(?:index|main|app|page|component)\.[a-z]+$/i

const words = (html: string) => html.replace(/<[^>]*>/g, '').replace(/&amp;/g, '&').replace(/&(?:quot|#34);/g, '"').replace(/&#39;/g, "'").replace(/\s+/g, ' ').trim()

/** What a page or document calls itself. */
export function ownTitle(kind: Kind, content: string): string | null {
  if (kind === 'diagram') return /^\s*(?:pie\s+(?:showData\s+)?)?(?:title|accTitle)\s*:?\s+(.+?)\s*$/m.exec(content)?.[1]?.replace(/^["']|["']$/g, '') ?? null
  if (kind === 'document') return /^#{1,2}\s+(.+?)\s*#*$/m.exec(content)?.[1]?.replace(/[*_`]/g, '') ?? null
  if (kind !== 'web') return null
  const said = /<title[^>]*>([\s\S]*?)<\/title>/i.exec(content)?.[1] ?? /<h1[^>]*>([\s\S]*?)<\/h1>/i.exec(content)?.[1]
  return (said && words(said)) || null
}

const SCRIPT = /^(?:js|javascript|ts|typescript)$/
/** A React component often comes as plain JavaScript. */
const typeOf = (said: string, content: string, closed: boolean) =>
  SCRIPT.test(said) && closed && /^import\b.*["']react["']/m.test(content) && isComponent(content, closed) ? (said.startsWith('t') ? 'tsx' : 'jsx') : said

export function kindOf(type: string, content: string, closed: boolean): Kind {
  if (/^(html?|svg)$/.test(type) || (/^(jsx|tsx)$/.test(type) && isComponent(content, closed))) return 'web'
  if (/^(mermaid|mmd)$/.test(type)) return 'diagram'
  return /^(md|markdown)$/.test(type) ? 'document' : 'code'
}

function toPiece(info: string, above: string, content: string, closed: boolean, at: number): Piece | null {
  const { language, name: said } = readInfo(info)
  const top = nameOnTop(language, content)
  if (top) content = content.split('\n').slice(1).join('\n')
  const swaps = swapsOf(content, closed)
  const file = said ?? top ?? nameAbove(above) ?? nameInside(content)
  const type = typeOf(file && ONLY_FILE.test(file) ? extension(file) : language, content, closed)
  const component = /^(jsx|tsx)$/.test(type)
  const lines = content.split('\n').length
  const kind = kindOf(type, content, closed)
  // the first mark may still be on its way
  if (swaps?.length || (swaps && /^\s*<</.test(content))) return { type: 'piece', kind, name: file, named: !!file, language: language || type, content, swaps, closed, at }
  // a few tags shown as an example are not a page
  const page = /<!doctype html|<html[\s>]|<body[\s>]|<svg[\s>]/i.test(content)
  const enough = file
    ? !closed || lines > 1
    : kind === 'diagram' ? !closed || lines > 1
    : kind === 'web' ? component ? lines >= 8 : page || (lines >= LONG && /<(?:script|style)[\s>]/i.test(content))
    : kind === 'document' ? lines >= 8
    : lines >= LONG && !IN_PLACE.has(language)
  if (!enough || FRAGMENT.test(content)) return null
  const title = file && !(kind === 'web' && ANY_PAGE.test(file)) ? null : ownTitle(kind, content)
  return { type: 'piece', kind, name: title ?? file, named: !!file && !title, language: component ? type : language || type, content, swaps, closed, at }
}

const OPENS = /^ {0,3}(`{3,}|~{3,})[ \t]*([^`\n]*)$/

/** Cuts an answer into words and pieces, in order. */
export function findPieces(text: string): Part[] {
  const out: Part[] = []
  const lines = text.split(/(?<=\n)/)
  let plain = ''
  let at = 0
  for (let i = 0; i < lines.length; i++) {
    const open = OPENS.exec(lines[i]!.trimEnd())
    if (!open) {
      plain += lines[i]
      at += lines[i]!.length
      continue
    }
    const fence = open[1]!
    const info = open[2]!.trim()
    // small models put code blocks inside a document without a longer fence around it
    const nests = /^(?:md|markdown)\b/i.test(info)
    let inner = false
    let end = i + 1
    for (; end < lines.length; end++) {
      const mark = OPENS.exec(lines[end]!.trimEnd())
      if (!mark || mark[1]![0] !== fence[0] || mark[1]!.length < fence.length) continue
      if (mark[2]!.trim()) inner = nests
      else if (inner) inner = false
      else break
    }
    const closed = end < lines.length
    const content = lines.slice(i + 1, end).join('').replace(/\n$/, '')
    const piece = toPiece(info, plain, content, closed, at)
    if (piece) {
      if (plain.trim()) out.push({ type: 'text', text: plain })
      plain = ''
      out.push(piece)
    } else plain += lines.slice(i, end + 1).join('')
    at += lines.slice(i, end + 1).join('').length
    i = end
  }
  if (plain.trim()) out.push({ type: 'text', text: plain })
  return out
}
