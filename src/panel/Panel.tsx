import { useEffect, useRef, useState, type ReactNode } from 'react'
import { Lines, OpenFile } from '../agent/Changed'
import { Markdown } from '../chat/Markdown'
import { shell } from '../host'
import { onPhone } from '../phone/on'
import { ProjectSide } from '../projects/About'
import { projectOf } from '../projects/state'
import { turnTo } from '../split/state'
import { attempt, Beside, useApp } from '../store'
import { text } from '../text'
import { Button, CopyButton, IconButton, Pick } from '../ui/parts'
import { useKnownSources } from '../web/state'
import { titleOf } from './Card'
import { ChangeBar, ChangeNote, usePointing } from './ChangeBar'
import { CodeView } from './CodeView'
import type { ChangedFile } from './contents'
import { FileView } from './FileView'
import type { Item, Place } from './items'
import { Overview } from './Overview'
import { fileName } from './page'
import { PageView } from './PageView'
import { toggle, useContents, usePanel, usePart, useShownFor } from './state'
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
  const { wide, widen, back, backTo } = usePanel()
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
function PieceView({ place: { item, version }, hidesChat }: { place: Place; hidesChat: () => boolean }) {
  const { found, toVersion } = usePanel()
  const sources = useKnownSources()
  const v = item.versions[version]!
  const count = item.versions.length
  const title = titleOf(item)
  const pointing = usePointing(item, v.content)
  // a newer one is being written, or this one never was to its end
  const can = version === count - 1 && !v.live && !v.cut && !item.changing
  return (
    <>
      <Head title={title}>
        <Versions at={version} count={count} go={toVersion} />
        {can && <IconButton icon="point" label={pointing.on ? t.point.close : t.point.open} aria-pressed={pointing.on} onClick={() => pointing.turn(!pointing.on)} />}
        <CopyButton value={v.content} label={text.copy} />
        <SaveButton key={v.ref} item={item} content={v.content} />
      </Head>
      {version < count - 1 && <div className="panel-note"><span>{t.isOlder}</span><Button onClick={() => toVersion(count - 1)}>{t.toLatest}</Button></div>}
      {v.cut && <div className="panel-note"><span>{t.cutAbout}</span></div>}
      <ChangeNote item={item} title={title} hidesChat={hidesChat} />
      {pointing.runs && <PageView items={found.items} item={item} version={version} title={title} pointing={pointing} />}
      {!pointing.runs && (
        <div ref={pointing.box} className="panel-piece">
          {item.kind === 'code' && <CodeView key={v.ref} code={v.content} language={item.language} file={item.name ?? undefined} live={v.live} />}
          {item.kind === 'document' && <div key={v.ref} className="panel-document" tabIndex={0}><Markdown text={v.content} sources={sources} /></div>}
        </div>
      )}
      {can && pointing.on && <ChangeBar title={title} pointing={pointing} />}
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

/** The two lists of the panel. A chat outside of a project only has its own. */
function Lists({ hidesChat }: { hidesChat: () => boolean }) {
  const project = useApp((s) => projectOf(s, s.open?.chat.projectId))
  const [part, toPart] = usePart()
  // a phone has a page for the project
  const both = project && !onPhone
  return (
    <>
      <header>
        {both
          ? <><Pick label={t.which} value={part} options={[['project', t.project], ['chat', t.chat]]} onPick={toPart} /><span className="space" /></>
          : <h2>{t.all}</h2>}
        <IconButton icon="close" label={t.close} onClick={toggle} />
      </header>
      {both && part === 'project' ? <ProjectSide project={project} /> : <Overview hidesChat={hidesChat} />}
    </>
  )
}

/** What the chat holds, or one thing of it, beside the chat. */
function Inside({ onUse }: { onUse: () => void }) {
  const { found, place, on, at, wide, follow } = usePanel()
  const { files, changed } = useContents()
  const box = useRef<HTMLElement>(null)
  // also when an answer starts, before it holds anything
  useEffect(follow, [found])
  if (!on) return null
  const change = at.is === 'change' && changed.find((c) => c.path === at.path)
  const file = at.is === 'file' && files.find((f) => f.id === at.id)
  const one = place || change || file
  const hidesChat = () => !box.current?.previousElementSibling?.clientWidth
  return (
    <aside ref={box} className={one ? (wide ? 'panel wide' : 'panel') : 'panel all'} aria-label={t.label} onPointerDownCapture={onUse} onFocusCapture={onUse}>
      {place && <PieceView key={place.item.id} place={place} hidesChat={hidesChat} />}
      {change && at.is === 'change' && <ChangeView file={change} messageId={at.messageId} />}
      {file && <><Head title={file.name} /><FileView key={file.id} file={file} /></>}
      {!one && <Lists hidesChat={hidesChat} />}
    </aside>
  )
}

/** The one sidebar on the right. In a split screen it belongs to the conversation in use, and what is done in it
 *  turns to that one. */
export function Panel() {
  const open = useApp((s) => s.open?.chat.id ?? null)
  const id = useShownFor() ?? open
  return <Beside.Provider value={id}><Inside onUse={() => { if (id) turnTo(id) }} /></Beside.Provider>
}

export function PanelButton() {
  const on = useShownFor() !== null
  return <IconButton className="panel-button" icon="panel" label={on ? t.close : t.open} aria-pressed={on} onClick={toggle} />
}
