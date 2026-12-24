import { memo } from 'react'
import { Markdown } from '../chat/Markdown'
import { told } from '../steps/say'
import { text } from '../text'
import type { Message } from '../types'
import { Icon } from '../ui/Icon'
import type { Item } from './items'
import { isComponent, isSvg } from './page'
import { useSources } from '../web/state'
import { usePanel } from './state'
import './panel.css'

const t = text.panel
export const ICONS = { web: 'web', diagram: 'diagram', code: 'code', document: 'file' } as const

/** The model's name for it, or what it looks like. */
export function titleOf(item: Item): string {
  if (item.name) return item.name
  if (item.kind === 'code') return t.codeIn(item.language)
  const begins = item.kind === 'diagram' && /^\s*(?:%%.*\n\s*|---[\s\S]*?---\s*)*([a-z]+)/i.exec(item.versions.at(-1)!.content)?.[1]
  return (begins && t.diagrams[begins]) || t.kinds[item.kind]
}

/** What to call it: "App", "Drawing", "Document". */
export function whatIs(item: Item): string {
  if (item.kind !== 'web') return t.kinds[item.kind]
  const { content } = item.versions.at(-1)!
  return isSvg(item, content) ? t.kinds.drawing : /<script\b/i.test(content) || isComponent(item) ? t.kinds.app : t.kinds.web
}

/** Stands in the answer for something that opens in the side panel. */
function Card({ at }: { at: string }) {
  const { found, place, on, go } = usePanel()
  const mine = found.places.get(at)
  if (!mine) return null
  const { item, version, change } = mine
  const v = item.versions[version]!
  const kind = whatIs(item)
  const about = change ? t.changing[change](kind) : v.live ? t.writing(kind) : v.cut ? t.cut(kind) : item.versions.length > 1 ? t.versionOf(kind, version + 1, item.versions.length) : kind
  return (
    <button type="button" className="card" aria-pressed={on && place?.item === item && place.version === version} onClick={() => go(at)}>
      <Icon name={ICONS[item.kind]} />
      <span><b>{titleOf(item)}</b><small>{about}</small></span>
    </button>
  )
}

const Words = memo(Markdown)

/** An answer, with a card in place of each piece. */
export function AnswerBody({ m }: { m: Message }) {
  const { found } = usePanel()
  const sources = useSources(m)
  const parts = found.answers.get(m.id) ?? [{ type: 'text' as const, text: told(m).answer }]
  return <>{parts.map((p, n) => (p.type === 'text' ? <Words key={n} text={p.text} sources={sources} /> : <Card key={n} at={p.ref} />))}</>
}
