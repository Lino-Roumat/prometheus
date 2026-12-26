import { useState, type ReactNode } from 'react'
import { openCreation } from '../panel/state'
import { ICONS, titleOf, whatIs } from '../panel/Card'
import { useCreations } from '../creations/state'
import { Picture } from '../projects/Picture'
import { byName, deleteProject } from '../projects/state'
import { deleteChat } from '../sidebar/change'
import { goTo, openChat, openProject, useApp } from '../store'
import { text } from '../text'
import { Icon } from '../ui/Icon'
import { Ask, Button, IconButton } from '../ui/parts'
import { archiveChat, archiveProject } from './state'
import './archive.css'

const t = text.archive

interface Line {
  id: string
  name: string
  about: string
  icon: ReactNode
  open: () => void
  back: () => void
  remove: { title: string; about: string; do: () => void }
}

function Group({ name, lines, onRemove }: { name: string; lines: Line[]; onRemove: (l: Line) => void }) {
  if (!lines.length) return null
  return (
    <section aria-label={name}>
      <h2>{name}</h2>
      <ul>
        {lines.map((l) => (
          <li key={l.id}>
            <button type="button" onClick={l.open}>{l.icon}<span><b>{l.name}</b><small>{l.about}</small></span></button>
            <Button aria-label={t.backOne(l.name)} onClick={l.back}>{t.back}</Button>
            <IconButton icon="bin" label={t.remove(l.name)} onClick={() => onRemove(l)} />
          </li>
        ))}
      </ul>
    </section>
  )
}

/** Everything the person put away, with the way back. */
export function ArchivePage() {
  const chats = useApp((s) => s.chats)
  const projects = useApp((s) => s.projects)
  const { archived: made, mark } = useCreations()
  const [removing, setRemoving] = useState<Line | null>(null)
  const side = text.side
  const own = text.projects
  const inProject = (id: string | null) => projects.find((p) => p.id === id)?.name
  const all: [string, Line[]][] = [
    [t.groups.projects, projects.filter((p) => p.archived).sort(byName).map((p) => ({
      id: p.id, name: p.name, about: own.has(chats.filter((c) => c.projectId === p.id).length, p.files.length), icon: <Picture icon={p.icon} colour={p.colour} />,
      open: () => openProject(p.id), back: () => void archiveProject(p, false), remove: { title: own.removeAsk, about: own.removeAbout(p, chats.filter((c) => c.projectId === p.id).length), do: () => void deleteProject(p.id) },
    }))],
    [t.groups.chats, chats.filter((c) => c.archived).map((c) => ({
      id: c.id, name: c.title, about: [inProject(c.projectId), own.when(c.updatedAt)].filter(Boolean).join(', '), icon: <Icon name="speech" />,
      open: () => void openChat(c.id), back: () => void archiveChat(c, false), remove: { title: side.removeAsk, about: side.removeAbout(c.title), do: () => void deleteChat(c) },
    }))],
    [t.groups.creations, made.map((c) => ({
      id: c.item.id, name: titleOf(c.item), about: [whatIs(c.item), own.when(c.at)].join(', '), icon: <Icon name={ICONS[c.item.kind]} />,
      open: () => void openCreation(c.chatId, c.item.versions.at(-1)!.ref), back: () => void mark(c.item.id, { hidden: false }),
      remove: { title: t.removeCreation, about: t.removeCreationAbout(titleOf(c.item)), do: () => void mark(c.item.id, { deleted: true }) },
    }))],
  ]
  return (
    <div className="projects archive">
      <header><div><h1>{t.title}</h1><p className="muted">{t.about}</p></div></header>
      {all.map(([name, lines]) => <Group key={name} name={name} lines={lines} onRemove={setRemoving} />)}
      {all.every(([, lines]) => !lines.length) && <div className="archive-empty"><Icon name="box" size={28} /><h2>{t.empty}</h2><p className="muted">{t.emptyAbout}</p></div>}
      {removing && <Ask title={removing.remove.title} about={removing.remove.about} yes={side.remove} onYes={removing.remove.do} onClose={() => setRemoving(null)} />}
    </div>
  )
}

/** The way there from a list, as long as something of that list is in the archive. */
export function ArchiveLink({ of }: { of: 'chats' | 'projects' }) {
  const away = useApp((s) => (of === 'chats' ? s.chats.filter((c) => c.archived).length : 0) + s.projects.filter((p) => p.archived).length)
  const there = useApp((s) => s.view === 'archive')
  return away ? <ToArchive count={away} there={there} /> : null
}

export const ToArchive = ({ count, there = false }: { count: number; there?: boolean }) => (
  <button type="button" className="quiet to-archive" aria-current={there ? 'page' : undefined} onClick={() => goTo('archive')}><Icon name="box" size={16} />{t.link(count)}</button>
)
