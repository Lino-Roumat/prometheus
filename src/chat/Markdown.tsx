import type { Element } from 'hast'
import 'katex/dist/katex.min.css'
import { memo, useMemo } from 'react'
import ReactMarkdown, { type Components } from 'react-markdown'
import rehypeKatex from 'rehype-katex'
import remarkGfm from 'remark-gfm'
import remarkMath from 'remark-math'
import { shell } from '../host'
import { attempt } from '../store'
import { blocks } from './blocks'
import type { WebSource } from '../types'
import { remarkCite } from '../web/sources'
import { CodeBox } from './CodeBox'

const plain = (n: Element): string => n.children.map((c) => (c.type === 'text' ? c.value : c.type === 'element' ? plain(c) : '')).join('')

const Link = ({ href, title, className, children }: { href?: string; title?: string; className?: string; children?: React.ReactNode }) => (
  <a href={href} title={title} className={className} onClick={(e) => { e.preventDefault(); if (href) void attempt(shell('open_link', { url: href })) }}>{children}</a>
)

const components: Components = {
  pre({ node }) {
    const code = node?.children[0]
    if (code?.type !== 'element') return null
    const names = code.properties.className
    const language = Array.isArray(names) ? String(names[0]).replace('language-', '') : ''
    // "```glsl water.glsl" names the file
    const file = /[\w./\\-]+\.\w+/.exec((code.data as { meta?: string } | undefined)?.meta ?? '')?.[0]
    return <CodeBox code={plain(code).replace(/\n$/, '')} language={language} file={file} />
  },
  a: ({ href, title, className, children }) => <Link href={href} title={title} className={className}>{children}</Link>,
  // a picture from the internet would tell its owner that this chat was opened, so it is only a link
  img: ({ src, alt }) => <Link href={typeof src === 'string' ? src : undefined}>{alt || src}</Link>,
  table: ({ children }) => <div className="table"><table>{children}</table></div>,
}

const NONE: WebSource[] = []

const Part = memo(function Part({ text, sources }: { text: string; sources: WebSource[] }) {
  return (
    <ReactMarkdown remarkPlugins={[remarkGfm, [remarkMath, { singleDollarTextMath: false }], [remarkCite, { sources }]]} rehypePlugins={[rehypeKatex]} components={components}>
      {text}
    </ReactMarkdown>
  )
})

/** Many models write formulas as \( \) and \[ \]. Code is left alone. */
const formulas = (t: string) =>
  t.replace(/(```[\s\S]*?(?:```|$)|`[^`\n]*`)|\\\[([\s\S]+?)\\\]|\\\((.+?)\\\)/g, (all, code, block, inline) =>
    code ? all : block !== undefined ? `\n$$\n${block.trim()}\n$$\n` : `$$${inline}$$`)

export function Markdown({ text, sources = NONE }: { text: string; sources?: WebSource[] }) {
  const parts = useMemo(() => blocks(formulas(text)), [text])
  return <div className="markdown">{parts.map((p, n) => <Part key={n} text={p} sources={sources} />)}</div>
}
