import { useRef, useState } from 'react'
import { Composer } from '../chat/Composer'
import { onPhone } from '../phone/on'
import { useApp } from '../store'
import { text } from '../text'
import type { FileInfo, Project } from '../types'
import { Repository } from '../github/Repository'
import { Icon } from '../ui/Icon'
import { Ask, IconButton, Popover } from '../ui/parts'
import { Row } from '../sidebar/Sidebar'
import { InstructionsDialog, ProjectDialog } from './Dialogs'
import { Folder } from './Folder'
import { LookButton } from './Picture'
import { addProjectFiles, deleteProject, projectOf, removeProjectFile, saveProject } from './state'

const t = text.projects

/** What can be done with a project as a whole. */
export function ProjectMenu({ project: p }: { project: Project }) {
  const [open, setOpen] = useState<'name' | 'delete' | null>(null)
  return (
    <>
      <Popover title={p.name} className="project-menu below" button={(b) => <IconButton icon="more" label={t.more(p.name)} {...b} />}>
        {(close) => (
          <>
            <button type="button" className="item" onClick={() => { close(); setOpen('name') }}><Icon name="pen" size={16} />{t.rename}</button>
            <button type="button" className="item" onClick={() => { close(); void saveProject(p.id, { pinned: !p.pinned }) }}><Icon name="pin" size={16} />{p.pinned ? t.unpin : t.pin}</button>
            <button type="button" className="item danger" onClick={() => { close(); setOpen('delete') }}><Icon name="close" size={16} />{t.remove}</button>
          </>
        )}
      </Popover>
      {open === 'name' && <ProjectDialog old={p} onClose={() => setOpen(null)} />}
      {open === 'delete' && <Ask title={t.removeAsk} about={t.removeAbout(p.name)} yes={t.remove} onYes={() => void deleteProject(p.id)} onClose={() => setOpen(null)} />}
    </>
  )
}

function Files({ project: p }: { project: Project }) {
  const picker = useRef<HTMLInputElement>(null)
  const [reading, setReading] = useState(0)
  const [over, setOver] = useState(false)
  const [removing, setRemoving] = useState<FileInfo | null>(null)
  const add = async (files: FileList) => {
    // the list is emptied as soon as the picker is reset
    const all = [...files]
    if (!all.length) return
    setReading((n) => n + 1)
    await addProjectFiles(p.id, all)
    setReading((n) => n - 1)
  }
  return (
    <section
      aria-label={t.files} data-over={over} data-takes-files
      onDragOver={() => setOver(true)} onDragLeave={() => setOver(false)}
      onDrop={(e) => { setOver(false); void add(e.dataTransfer.files) }}
    >
      <div className="aside-title"><h2>{t.files}</h2><IconButton icon="plus" label={t.addFiles} onClick={() => picker.current!.click()} /></div>
      <input ref={picker} type="file" multiple hidden onChange={(e) => { void add(e.target.files!); e.target.value = '' }} />
      <ul>
        {p.files.map((f) => (
          <li key={f.id} title={f.name}>
            <Icon name="file" /><span>{f.name}</span>{f.inside && <small>{text.inside(f.inside)}</small>}
            <IconButton icon="close" size={14} label={t.removeFile(f.name)} onClick={() => setRemoving(f)} />
          </li>
        ))}
      </ul>
      {reading > 0 && <p className="muted" role="status">{t.reading}</p>}
      <p className="muted">{p.files.length ? t.filesAbout : t.noFiles}</p>
      {removing && <Ask title={t.removeFileAsk} about={t.removeFileAbout(removing.name)} yes={t.removeFileYes} onYes={() => void removeProjectFile(p.id, removing.id)} onClose={() => setRemoving(null)} />}
    </section>
  )
}

/** What the models get to know in this project, and where they work. */
export function ProjectAbout({ project: p }: { project: Project }) {
  const [editing, setEditing] = useState(false)
  return (
    <>
      <aside aria-label={t.side}>
        <section aria-label={t.instructions}>
          <div className="aside-title"><h2>{t.instructions}</h2><IconButton icon="pen" label={t.editInstructions} onClick={() => setEditing(true)} /></div>
          <p className="muted words">{p.instructions || t.noInstructions}</p>
        </section>
        <Files project={p} />
        <Folder project={p} />
        <Repository key={p.id} project={p} />
      </aside>
      {editing && <InstructionsDialog project={p} onClose={() => setEditing(false)} />}
    </>
  )
}

export function ProjectName({ project: p }: { project: Project }) {
  return (
    <div className="project-name">
      <LookButton look={p} onPick={(l) => void saveProject(p.id, l)} />
      <div><h1>{p.name}</h1>{p.about && <p className="muted">{p.about}</p>}</div>
      {!onPhone && <ProjectMenu project={p} />}
    </div>
  )
}

export function ProjectChats({ project: p }: { project: Project }) {
  const chats = useApp((s) => s.chats).filter((c) => c.projectId === p.id)
  return (
    <section className="project-chats" aria-label={t.chats}>
      <h2>{t.chats}</h2>
      {chats.map((c) => <Row key={c.id} chat={c} when={t.when(c.updatedAt)} />)}
      {!chats.length && <p className="muted">{t.noChats}</p>}
    </section>
  )
}

export function ProjectPage() {
  const p = useApp((s) => projectOf(s, s.projectId))
  if (!p) return null
  return (
    <div className="project"><div className="project-body">
      <div className="project-main">
        <div className="project-top">
          <ProjectName project={p} />
          <Composer key={p.id} projectId={p.id} placeholder={t.ask} />
        </div>
        <ProjectChats project={p} />
      </div>
      <ProjectAbout key={p.id} project={p} />
    </div></div>
  )
}
