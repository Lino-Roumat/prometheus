// Prepares a web page for the sealed preview, and names for saved files.

import type { Item } from './items'

const base = (path: string) => path.replace(/[?#].*$/, '').split(/[/\\]/).pop()!.toLowerCase()

/** A page written as several files is put back together, because the preview cannot fetch the others. */
export function wholePage(items: Item[], item: Item, version: number): string {
  const until = item.versions[version + 1]?.at ?? Infinity
  const other = (path: string): string | null => {
    if (/^(?:[a-z]+:)?\/\//i.test(path)) return null
    const file = items.find((i) => i !== item && i.kind === 'code' && i.name && base(i.name) === base(path))
    return file?.versions.findLast((v) => v.at < until)?.content ?? null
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

/** The page counts on something from the internet, so it may look or work wrong. */
export const wantsInternet = (html: string) =>
  /<(?:script|img|iframe|video|audio|source)\b[^>]*\bsrc\s*=\s*["']?(?:https?:)?\/\//i.test(html)
  || /<link\b(?=[^>]*stylesheet)[^>]*\bhref\s*=\s*["']?(?:https?:)?\/\//i.test(html)
  || /@import\s+(?:url\()?["']?https?:|\burl\(\s*["']?https?:|\bfetch\(\s*["'`]https?:|\bfrom\s+["']https?:/i.test(html)

const ENDS: Record<string, string> = {
  javascript: 'js', typescript: 'ts', python: 'py', rust: 'rs', csharp: 'cs', 'c#': 'cs', 'c++': 'cpp', kotlin: 'kt', ruby: 'rb', markdown: 'md',
  shell: 'sh', bash: 'sh', powershell: 'ps1', yaml: 'yml', text: 'txt', plaintext: 'txt', perl: 'pl', haskell: 'hs', matlab: 'm', latex: 'tex',
}

/** A name Windows accepts, with the ending that suits the content. */
export function fileName(item: Item, name: string): string {
  const clean = (item.named ? name.split(/[/\\]/).pop()! : name).replace(/[<>:"/\\|?*\u0000-\u001f]/g, ' ').replace(/\s+/g, ' ').trim().replace(/[. ]+$/, '').slice(0, 100)
  const safe = !clean || /^(?:con|prn|aux|nul|com\d|lpt\d)(?:\.|$)/i.test(clean) ? `_${clean}` : clean
  if (item.named && /\.[a-z][a-z0-9]{0,9}$/i.test(safe)) return safe
  const svg = item.language === 'svg' || /^\s*<svg/i.test(item.versions.at(-1)!.content)
  const end = item.kind === 'document' ? 'md' : item.kind === 'web' ? (svg ? 'svg' : 'html') : ENDS[item.language] ?? (/^[a-z0-9]{1,10}$/.test(item.language) ? item.language : 'txt')
  return `${safe}.${end}`
}
