import { useLayoutEffect, useRef, useState } from 'react'
import { FileRow } from '../files/Files'
import { Repository } from '../github/Repository'
import { openProject } from '../store'
import { text } from '../text'
import type { FileInfo, Project } from '../types'
import { Icon } from '../ui/Icon'
import { Ask, IconButton } from '../ui/parts'
import { InstructionsDialog } from './Dialogs'
import { Folder } from './Folder'
import { Tile } from './Picture'
import { addProjectFiles, removeProjectFile } from './state'

const t = text.projects

/** Some are pages long, so at first only their beginning is there. */
function Instructions({ project: p }: { project: Project }) {
  const [editing, setEditing] = useState(false)
  const [whole, setWhole] = useState(false)
  const [long, setLong] = useState(false)
  const words = useRef<HTMLParagraphElement>(null)
  useLayoutEffect(() => {
    const at = words.current!
    if (!whole) setLong(at.scrollHeight > at.clientHeight + 4)
  }, [p.instructions, whole])
  return (
    <section aria-label={t.instructions}>
      <div className="aside-title"><h2>{t.instructions}</h2><IconButton icon="pen" label={t.editInstructions} onClick={() => setEditing(true)} /></div>
      <p ref={words} className={whole ? 'muted words' : 'muted words few'}>{p.instructions || t.noInstructions}</p>
      {long && <button type="button" className="quiet" aria-expanded={whole} onClick={() => setWhole(!whole)}>{whole ? text.chat.less : text.chat.more}</button>}
      {editing && <InstructionsDialog project={p} onClose={() => setEditing(false)} />}
    </section>
  )
}

function Files({ project: p, onOpen }: { project: Project; onOpen: (file: string) => void }) {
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
            <FileRow file={f} onOpen={() => onOpen(f.id)} />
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
export const ProjectAbout = ({ project: p, onOpen }: { project: Project; onOpen: (file: string) => void }) => (
  <>
    <Instructions project={p} />
    <Files project={p} onOpen={onOpen} />
    <Folder project={p} />
    <Repository key={p.id} project={p} />
  </>
)

/** The same in the panel beside a conversation, with the way to the page of the project. */
export const ProjectSide = ({ project: p, onOpen }: { project: Project; onOpen: (file: string) => void }) => (
  <div className="panel-all about" tabIndex={-1}>
    <button type="button" className="to-project" title={text.panel.toProject} onClick={() => openProject(p.id)}>
      <Tile icon={p.icon} colour={p.colour} />
      <span><b>{p.name}</b><small>{text.panel.toProject}</small></span>
      <Icon name="right" size={16} />
    </button>
    <ProjectAbout key={p.id} project={p} onOpen={onOpen} />
  </div>
)
