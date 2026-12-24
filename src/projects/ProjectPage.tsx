import { useRef, useState } from 'react'
import { ChatPage } from '../chat/ChatPage'
import { Composer } from '../chat/Composer'
import { Panel } from '../panel/Panel'
import { usePanel } from '../panel/state'
import { onPhone } from '../phone/on'
import { mainOf, useApp } from '../store'
import { text } from '../text'
import type { FileInfo, Project } from '../types'
import { Repository } from '../github/Repository'
import { Icon } from '../ui/Icon'
import { Ask, IconButton, Popover } from '../ui/parts'
import { ProjectLead, Threads } from '../threads/Threads'
import { endMain } from '../threads/state'
import { InstructionsDialog, ProjectDialog } from './Dialogs'
import { Folder } from './Folder'
import { LookButton, Tile } from './Picture'
import { addProjectFiles, deleteProject, projectOf, removeProjectFile, saveProject } from './state'

const t = text.projects

/** What can be done with a project as a whole. */
export function ProjectMenu({ project: p }: { project: Project }) {
  const [open, setOpen] = useState<'name' | 'main' | 'delete' | null>(null)
  const begun = useApp((s) => !!mainOf(s, p.id))
  return (
    <>
      <Popover title={p.name} className="project-menu below" button={(b) => <IconButton icon="more" label={t.more(p.name)} {...b} />}>
        {(close) => (
          <>
            <button type="button" className="item" onClick={() => { close(); setOpen('name') }}><Icon name="pen" size={16} />{t.rename}</button>
            <button type="button" className="item" onClick={() => { close(); void saveProject(p.id, { pinned: !p.pinned }) }}><Icon name="pin" size={16} />{p.pinned ? t.unpin : t.pin}</button>
            {begun && <button type="button" className="item" onClick={() => { close(); setOpen('main') }}><Icon name="speech" size={16} />{text.threads.fresh}</button>}
            <button type="button" className="item danger" onClick={() => { close(); setOpen('delete') }}><Icon name="close" size={16} />{t.remove}</button>
          </>
        )}
      </Popover>
      {open === 'name' && <ProjectDialog old={p} onClose={() => setOpen(null)} />}
      {open === 'main' && <Ask title={text.threads.freshAsk} about={text.threads.freshAbout} yes={text.threads.freshYes} onYes={() => void endMain(p.id)} onClose={() => setOpen(null)} />}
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
      <section aria-label={t.instructions}>
        <div className="aside-title"><h2>{t.instructions}</h2><IconButton icon="pen" label={t.editInstructions} onClick={() => setEditing(true)} /></div>
        <p className="muted words">{p.instructions || t.noInstructions}</p>
      </section>
      <Files project={p} />
      <Folder project={p} />
      <Repository key={p.id} project={p} />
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

/** The same beside the conversation, where there is less room. */
function ProjectHead({ project: p }: { project: Project }) {
  return (
    <header>
      <Tile icon={p.icon} colour={p.colour} />
      <div><h1>{p.name}</h1>{p.about && <p className="muted">{p.about}</p>}</div>
      <ProjectMenu project={p} />
    </header>
  )
}

/** The main chat of a project, with its threads and everything about it beside. */
export function ProjectPage() {
  const p = useApp((s) => projectOf(s, s.projectId))
  const begun = useApp((s) => !!mainOf(s, s.projectId))
  const open = useApp((s) => !!s.open)
  const { on } = usePanel()
  // in a narrow window there is only room for one of the two
  const [side, setSide] = useState(false)
  if (!p) return null
  const lead = <ProjectLead project={p} open={side} onClick={() => setSide(!side)} />
  return (
    <div className="project" data-side={side}>
      <div className="beside project-body">
        {begun || open
          ? <div className="talk">{lead}{open && <ChatPage />}</div>
          : (
            <div className="project-main">
              <ProjectName project={p} />
              <Composer key={p.id} projectId={p.id} main placeholder={text.threads.mainPlaceholder} />
              <p className="muted">{text.threads.mainAbout}</p>
            </div>
          )}
        {!on && (
          <aside className="about" aria-label={t.side}>
            {(begun || open) && <>{lead}<ProjectHead project={p} /></>}
            <Threads key={p.id} project={p} />
            <ProjectAbout key={`about:${p.id}`} project={p} />
          </aside>
        )}
        {open && <Panel />}
      </div>
    </div>
  )
}
