import { useEffect, useRef, useState, type ReactNode } from 'react'
import { Lines, OpenFile } from '../agent/Changed'
import { Markdown } from '../chat/Markdown'
import { shell } from '../host'
import { onPhone } from '../phone/on'
import { attempt } from '../store'
import { text } from '../text'
import { Button, CopyButton, IconButton } from '../ui/parts'
import { useKnownSources } from '../web/state'
import { titleOf } from './Card'
import { CodeView } from './CodeView'
import type { ChangedFile } from './contents'
import { FileView } from './FileView'
import type { Item, Place } from './items'
import { Overview } from './Overview'
import { fileName } from './page'
import { PageView } from './PageView'
import { useContents, usePanel } from './state'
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

function Versions({ at, count, go, label = t.versions, older = t.older, newer = t.newer }: { at: number; count: number; go: (n: number) => void; label?: string; older?: string; newer?: string }) {
  if (count < 2) return null
  return (
    <div className="versions" role="group" aria-label={label}>
      <IconButton icon="left" size={16} label={older} disabled={at === 0} onClick={() => go(at - 1)} />
      <span>{t.count(at + 1, count)}</span>
      <IconButton icon="right" size={16} label={newer} disabled={at === count - 1} onClick={() => go(at + 1)} />
    </div>
  )
}

/** The top of one thing, with the way back to the list. */
function Head({ title, hint = title, children }: { title: string; hint?: string; children?: ReactNode }) {
  const { toggle, wide, widen, back, backTo } = usePanel()
  return (
    <header>
      <IconButton icon="back" label={backTo} onClick={back} />
      <h2 title={hint}>{title}</h2>
      {children}
      {!onPhone && <IconButton icon={wide ? 'smaller' : 'larger'} label={wide ? t.smaller : t.larger} onClick={widen} />}
      <IconButton icon="close" label={t.close} onClick={toggle} />
    </header>
  )
}

/** Code, a document or a web page that a model wrote. */
function PieceView({ place: { item, version } }: { place: Place }) {
  const { found, toVersion } = usePanel()
  const sources = useKnownSources()
  const v = item.versions[version]!
  const count = item.versions.length
  const title = titleOf(item)
  return (
    <>
      <Head title={title}>
        <Versions at={version} count={count} go={toVersion} />
        <CopyButton value={v.content} label={text.copy} />
        <SaveButton key={v.ref} item={item} content={v.content} />
      </Head>
      {version < count - 1 && <div className="panel-note"><span>{t.isOlder}</span><Button onClick={() => toVersion(count - 1)}>{t.toLatest}</Button></div>}
      {v.cut && <div className="panel-note"><span>{t.cutAbout}</span></div>}
      {(item.kind === 'web' || item.kind === 'diagram') && <PageView items={found.items} item={item} version={version} title={title} />}
      {item.kind === 'code' && <CodeView key={v.ref} code={v.content} language={item.language} file={item.name ?? undefined} live={v.live} />}
      {item.kind === 'document' && <div key={v.ref} className="panel-document" tabIndex={0}><Markdown text={v.content} sources={sources} /></div>}
    </>
  )
}

/** What the answers changed in one file of the project. */
function ChangeView({ file, messageId }: { file: ChangedFile; messageId?: string }) {
  const { show } = usePanel()
  const known = file.times.findIndex((c) => c.messageId === messageId)
  const n = known < 0 ? file.times.length - 1 : known
  const { messageId: from, there, kind } = file.times[n]!
  const go = (to: number) => show({ is: 'change', path: file.path, messageId: file.times[to]!.messageId })
  return (
    <>
      <Head title={file.path.split('/').pop()!} hint={file.path}>
        <Versions at={n} count={file.times.length} go={go} label={t.changes} older={t.olderChange} newer={t.newerChange} />
        {there && kind !== 'deleted' && <OpenFile messageId={from} path={file.path} />}
      </Head>
      <div className="panel-change">
        <p className="muted">{text.agent.changes.kinds[kind]}: {file.path}</p>
        <Lines key={from} messageId={from} path={file.path} />
      </div>
    </>
  )
}

/** What the chat holds, or one thing of it, beside the chat. */
export function Panel() {
  const { found, place, on, at, wide, follow, toggle } = usePanel()
  const { files, changed } = useContents()
  const box = useRef<HTMLElement>(null)
  // also when an answer starts, before it holds anything
  useEffect(follow, [found])
  if (!on) return null
  const change = at.is === 'change' && changed.find((c) => c.path === at.path)
  const file = at.is === 'file' && files.find((f) => f.id === at.id)
  const one = place || change || file
  return (
    <aside ref={box} className={one ? (wide ? 'panel wide' : 'panel') : 'panel all'} aria-label={t.label}>
      {place && <PieceView place={place} />}
      {change && at.is === 'change' && <ChangeView file={change} messageId={at.messageId} />}
      {file && <><Head title={file.name} /><FileView key={file.id} file={file} /></>}
      {!one && (
        <>
          <header>
            <h2>{t.all}</h2>
            <IconButton icon="close" label={t.close} onClick={toggle} />
          </header>
          <Overview hidesChat={() => !box.current?.previousElementSibling?.clientWidth} />
        </>
      )}
    </aside>
  )
}

export function PanelButton() {
  const { on, toggle } = usePanel()
  return <IconButton className="panel-button" icon="panel" label={on ? t.close : t.open} aria-pressed={on} onClick={toggle} />
}
