import { useState } from 'react'
import { ArchiveLink } from '../archive/ArchivePage'
import { listed } from '../archive/listed'
import { openProject, useApp } from '../store'
import { text } from '../text'
import { Icon } from '../ui/Icon'
import { Button, FindBox } from '../ui/parts'
import { ProjectDialog } from './Dialogs'
import { Tile } from './Picture'
import { useProjectPopup } from './ProjectPopup'
import { lastUse } from './state'

const t = text.projects

export function ProjectsPage() {
  const menu = useProjectPopup()
  const projects = useApp((s) => listed(s).projects)
  const chats = useApp((s) => listed(s).chats)
  const [words, setWords] = useState('')
  const [making, setMaking] = useState(false)
  const wanted = words.trim().toLowerCase()
  const shown = projects
    .filter((p) => `${p.name} ${p.about}`.toLowerCase().includes(wanted))
    .map((p) => ({ p, last: lastUse(p, chats) }))
    .sort((a, b) => b.last - a.last)
  return (
    <div className="projects">
      {menu.content}
      <header>
        <h1>{t.title}</h1>
        {projects.length > 0 && <FindBox label={t.find} value={words} onChange={setWords} />}
        <Button kind="main" onClick={() => setMaking(true)}><Icon name="plus" />{t.new}</Button>
      </header>
      <div className="project-cells">
        {shown.map(({ p, last }) => (
          <button key={p.id} type="button" aria-label={p.name} onContextMenu={e => menu.open(e, p)} onClick={() => openProject(p.id)}>
            <Tile {...p} />
            <b>{p.name}</b>
            <span className="muted">{p.about}</span>
            <small><span>{t.has(chats.filter((c) => c.projectId === p.id).length, p.files.length)}</span><span>{t.when(last)}</span></small>
          </button>
        ))}
        {!wanted && (
          <button type="button" className="new-cell" onClick={() => setMaking(true)}>
            <span className="tile"><Icon name="plus" /></span>
            <b>{t.new}</b>
            <span className="muted">{t.newAbout}</span>
          </button>
        )}
      </div>
      {!!wanted && !shown.length && <p className="muted none">{t.none}</p>}
      <ArchiveLink of="projects" />
      {making && <ProjectDialog onClose={() => setMaking(false)} />}
    </div>
  )
}
