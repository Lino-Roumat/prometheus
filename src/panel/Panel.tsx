import { useEffect, useState } from 'react'
import { Markdown } from '../chat/Markdown'
import { shell } from '../host'
import { attempt } from '../store'
import { text } from '../text'
import { Button, CopyButton, IconButton } from '../ui/parts'
import { useKnownSources } from '../web/state'
import { titleOf } from './Card'
import { CodeView } from './CodeView'
import type { Item } from './items'
import { fileName } from './page'
import { PageView } from './PageView'
import { usePanel } from './state'
import './panel.css'

const t = text.panel

function SaveButton({ item, content }: { item: Item; content: string }) {
  const [done, setDone] = useState(false)
  useEffect(() => {
    if (!done) return
    const timer = setTimeout(() => setDone(false), 1500)
    return () => clearTimeout(timer)
  }, [done])
  // false when the person closed the window without saving
  const save = async () => setDone((await attempt(shell<boolean>('save_text', { name: fileName(item, titleOf(item)), text: content }))) === true)
  return <IconButton icon={done ? 'check' : 'save'} label={done ? t.saved : t.save} onClick={() => void save()} />
}

function Versions({ at, count, go }: { at: number; count: number; go: (n: number) => void }) {
  return (
    <div className="versions" role="group" aria-label={t.versions}>
      <IconButton icon="left" size={16} label={t.older} disabled={at === 0} onClick={() => go(at - 1)} />
      <span>{t.count(at + 1, count)}</span>
      <IconButton icon="right" size={16} label={t.newer} disabled={at === count - 1} onClick={() => go(at + 1)} />
    </div>
  )
}

/** Code, documents and web pages beside the chat. */
export function Panel() {
  const { found, place, on, follow, toggle, toVersion } = usePanel()
  const sources = useKnownSources()
  // also when an answer starts, before it holds anything
  useEffect(follow, [found])
  if (!on || !place) return null
  const { item, version } = place
  const v = item.versions[version]!
  const count = item.versions.length
  const title = titleOf(item)
  return (
    <aside className="panel" aria-label={t.label}>
      <header>
        <h2 title={title}>{title}</h2>
        {count > 1 && <Versions at={version} count={count} go={toVersion} />}
        <CopyButton value={v.content} label={text.copy} />
        <SaveButton key={v.ref} item={item} content={v.content} />
        <IconButton icon="close" label={t.close} onClick={toggle} />
      </header>
      {version < count - 1 && <div className="panel-note"><span>{t.isOlder}</span><Button onClick={() => toVersion(count - 1)}>{t.toLatest}</Button></div>}
      {v.cut && <div className="panel-note"><span>{t.cutAbout}</span></div>}
      {item.kind === 'web' && <PageView items={found.items} item={item} version={version} title={title} />}
      {item.kind === 'code' && <CodeView key={v.ref} code={v.content} language={item.language} file={item.name ?? undefined} live={v.live} />}
      {item.kind === 'document' && <div key={v.ref} className="panel-document" tabIndex={0}><Markdown text={v.content} sources={sources} /></div>}
    </aside>
  )
}

export function PanelButton() {
  const { found, on, toggle } = usePanel()
  const none = found.items.length === 0
  return <IconButton className="panel-button" icon="panel" label={none ? t.empty : on ? t.close : t.open} aria-pressed={on} disabled={none} onClick={toggle} />
}
