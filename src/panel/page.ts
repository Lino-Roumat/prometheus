// Prepares a web page for the sealed preview, and names for saved files.

import type { Item } from './items'
import { componentPage, diagramPage, withLibraries } from './libraries'

/** A path in the preview's own files. A URL must never select a local script with the same name. */
function localPath(value: string, folder = ''): string | null {
  const path = value.trim().replace(/[?#].*$/, '').replace(/\\/g, '/')
  if (!path || /^(?:[a-z][a-z0-9+.-]*:|\/\/)/i.test(path) || path.endsWith('/')) return null
  const parts: string[] = []
  for (const part of (path.startsWith('/') ? path : folder + path).split('/')) {
    if (!part || part === '.') continue
    if (part === '..') {
      if (!parts.pop()) return null
    } else parts.push(part.toLowerCase())
  }
  return parts.join('/') || null
}

export const isSvg = (item: Item, content: string) => item.language === 'svg' || /^\s*(?:<\?xml[^>]*>\s*)?<svg/i.test(content)
export const isComponent = (item: Item) => /^(?:jsx|tsx)$/.test(item.language)
const DRAWING = '<style>body{margin:0;min-height:100vh;display:grid;place-items:center}svg{max-width:100%;max-height:100vh}</style>'

/** A page for the sealed preview. */
export interface Page {
  /** The marks of the libraries it counts on. They come before everything else. */
  marks: string
  html: string
  /** What the numbers of lines in its messages are about. */
  lines: string
}

/** Everything the preview needs to show this version. */
export function wholePage(items: Item[], item: Item, version: number): Page {
  const { content } = item.versions[version]!
  if (item.kind === 'diagram') return { ...diagramPage(content), lines: '' }
  if (isComponent(item)) return { ...withLibraries(componentPage(content)), lines: content }
  if (isSvg(item, content)) return { marks: '', html: DRAWING + content, lines: '' }
  const page = withLibraries(oneFile(items, item, version))
  return { ...page, lines: page.html }
}

/** With what was done in it last time. */
export const withKept = ({ marks, html }: Page, kept: Record<string, string>) =>
  `${marks}<script>__prometheus.begin(${JSON.stringify(kept).replace(/</g, '\\u003c')})</script>${html}`

/** A page written as several files is put back together, because the preview cannot fetch the others. */
function oneFile(items: Item[], item: Item, version: number): string {
  const until = item.versions[version + 1]?.at ?? Infinity
  const page = item.named && item.name ? localPath(item.name) : null
  const folder = page ? page.slice(0, page.lastIndexOf('/') + 1) : ''
  const other = (path: string): string | null => {
    const target = localPath(path, folder)
    if (!target) return null
    let content: string | null = null
    for (const file of items) {
      if (file === item || file.kind !== 'code' || !file.name || localPath(file.name) !== target) continue
      const available = file.versions.findLast((v) => v.at < until)
      if (!available) continue
      // Two names can resolve to the same path. Never guess which script to run.
      if (content !== null) return null
      content = available.content
    }
    return content
  }
  return item.versions[version]!.content
    .replace(/<link\b[^>]*>/gi, (tag) => {
      const css = /rel\s*=\s*["']?stylesheet/i.test(tag) && other(/href\s*=\s*["']?([^"'\s>]+)/i.exec(tag)?.[1] ?? '')
      return css ? `<style>${css.replace(/<\/style/gi, '<\\/style')}</style>` : tag
    })
    .replace(/<script\b([^>]*?)\bsrc\s*=\s*["']?([^"'\s>]+)["']?([^>]*)>\s*<\/script>/gi, (tag, before, src, after) => {
      const js = other(src)
      if (!js) return tag
      const safe = js.replace(/<\/script/gi, '<\\/script')
      const rest = `${before} ${after}`
      // files marked "defer" expect the page to be there already
      if (/\bdefer\b/i.test(rest) && !/module/i.test(rest)) return `<script>addEventListener('DOMContentLoaded',()=>{const s=document.createElement('script');s.textContent=${JSON.stringify(js).replace(/</g, '\\u003c')};document.head.append(s)})</script>`
      return `<script${/type\s*=\s*["']?module/i.test(rest) ? ' type="module"' : ''}>${safe}</script>`
    })
}

const ENDS: Record<string, string> = {
  javascript: 'js', typescript: 'ts', python: 'py', rust: 'rs', csharp: 'cs', 'c#': 'cs', 'c++': 'cpp', kotlin: 'kt', ruby: 'rb', markdown: 'md',
  shell: 'sh', bash: 'sh', powershell: 'ps1', yaml: 'yml', text: 'txt', plaintext: 'txt', perl: 'pl', haskell: 'hs', matlab: 'm', latex: 'tex',
}

/** A name Windows accepts, with the ending that suits the content. */
export function fileName(item: Item, name: string): string {
  const clean = (item.named ? name.split(/[/\\]/).pop()! : name).replace(/[<>:"/\\|?*\u0000-\u001f]/g, ' ').replace(/\s+/g, ' ').trim().replace(/[. ]+$/, '').slice(0, 100)
  const safe = !clean || /^(?:con|prn|aux|nul|com\d|lpt\d)(?:\.|$)/i.test(clean) ? `_${clean}` : clean
  if (item.named && /\.[a-z][a-z0-9]{0,9}$/i.test(safe)) return safe
  const svg = isSvg(item, item.versions.at(-1)!.content)
  const end = item.kind === 'document' ? 'md' : item.kind === 'diagram' ? 'mmd' : item.kind === 'web' ? (svg ? 'svg' : isComponent(item) ? item.language : 'html') : ENDS[item.language] ?? (/^[a-z0-9]{1,10}$/.test(item.language) ? item.language : 'txt')
  return `${safe}.${end}`
}
