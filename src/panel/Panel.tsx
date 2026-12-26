import { useEffect, useRef, type ReactNode } from 'react'
import { Lines, OpenFile } from '../agent/Changed'
import { Markdown } from '../chat/Markdown'
import { canChange } from '../files/item'
import { FileView } from '../files/FileView'
import { changedIn } from '../files/steps'
import { onPhone } from '../phone/on'
import { ProjectSide } from '../projects/About'
import { projectOf } from '../projects/state'
import { turnTo } from '../split/state'
import { Beside, openChat, useApp } from '../store'
import { text } from '../text'
import type { FileInfo } from '../types'
import { Button, IconButton, Pick } from '../ui/parts'
import { useKnownSources } from '../web/state'
import { nameOf } from '../threads/state'
import { titleOf } from './Card'
import { ChangeNote } from './ChangeBar'
import { CodeView } from './CodeView'
import type { ChangedFile } from './contents'
import type { Place } from './items'
import { ItemView, Versions } from './ItemView'
import { Overview } from './Overview'
import { toggle, useContents, usePanel, usePart, useShownFor } from './state'
import './panel.css'

const t = text.panel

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

/** Says that this version came from another conversation, and leads there. */
function From({ chat: id }: { chat?: string | null }) {
  const chat = useApp((s) => (id && id !== s.open?.chat.id ? s.chats.find((c) => c.id === id) : undefined))
  return chat && <div className="panel-note"><span>{text.links.from(nameOf(chat))}</span><Button onClick={() => void openChat(chat.id)}>{text.links.toChat}</Button></div>
}

/** Code, a document or a web page that a model wrote. */
function PieceView({ place: { item, version }, hidesChat }: { place: Place; hidesChat: () => boolean }) {
  const { found, asked, toVersion } = usePanel()
  const sources = useKnownSources()
  const v = item.versions[version]!
  const last = item.versions.length - 1
  const title = titleOf(item)
  return (
    <ItemView
      items={found.items} item={item} version={version} at={version} count={last + 1} go={toVersion}
      // a newer one is being written, or this one never was to its end
      can={version === last && !v.live && !v.cut && !item.changing}
      head={(name, buttons) => <Head title={name}>{buttons}</Head>}
      note={<><From chat={v.held?.chat} /><ChangeNote title={title} changing={item.changing} missed={item.missed} changed={found.items.some((i) => i.versions.some((x) => x.messageId === asked))} hidesChat={hidesChat} /></>}
    >
      {item.kind === 'code' && <CodeView key={v.ref} code={v.content} language={item.language} file={item.name ?? undefined} live={v.live} />}
      {item.kind === 'document' && <div key={v.ref} className="panel-document" tabIndex={0}><Markdown text={v.content} sources={sources} /></div>}
    </ItemView>
  )
}

/** A file of the project, or one the person added to a question. */
function FileInChat({ file, own, all, hidesChat }: { file: FileInfo; own: boolean; all: FileInfo[]; hidesChat: () => boolean }) {
  const { asked } = usePanel()
  // it was asked for here, and the answer did it
  const changed = useApp((s) => !!s.open?.messages.some((m) => m.id === asked && changedIn(m).includes(file.id)))
  return (
    <FileView
      file={file} all={all} can={own && canChange(file)} head={(name, buttons) => <Head title={name}>{buttons}</Head>}
      note={own && <ChangeNote title={file.name} changing={false} missed={false} changed={changed} hidesChat={hidesChat} />}
    />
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
  const { show } = usePanel()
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
      {both && part === 'project' ? <ProjectSide project={project} onOpen={(id) => show({ is: 'file', id, own: true })} /> : <Overview hidesChat={hidesChat} />}
    </>
  )
}

/** What the chat holds, or one thing of it, beside the chat. */
function Inside({ onUse }: { onUse: () => void }) {
  const { found, place, on, at, wide, follow } = usePanel()
  const { files, changed } = useContents()
  const project = useApp((s) => projectOf(s, s.open?.chat.projectId))
  const box = useRef<HTMLElement>(null)
  // also when an answer starts, before it holds anything
  useEffect(follow, [found])
  if (!on) return null
  const change = at.is === 'change' && changed.find((c) => c.path === at.path)
  const own = at.is === 'file' && project?.files.find((f) => f.id === at.id)
  const file = own || (at.is === 'file' && files.find((f) => f.id === at.id))
  const one = place || change || file
  const hidesChat = () => !box.current?.previousElementSibling?.clientWidth
  return (
    <aside ref={box} className={one ? (wide ? 'panel wide' : 'panel') : 'panel all'} aria-label={t.label} onPointerDownCapture={onUse} onFocusCapture={onUse}>
      {place && <PieceView key={place.item.id} place={place} hidesChat={hidesChat} />}
      {change && at.is === 'change' && <ChangeView file={change} messageId={at.messageId} />}
      {file && <FileInChat key={file.id} file={file} own={!!own} all={own ? project!.files : files} hidesChat={hidesChat} />}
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
