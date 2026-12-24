import { useState, type MouseEvent } from 'react'
import { archiveProject } from '../archive/state'
import { openProject } from '../store'
import { text } from '../text'
import type { Project } from '../types'
import { usePopup } from '../ui/Popup'
import { Ask } from '../ui/parts'
import { ProjectDialog } from './Dialogs'
import { deleteProject, saveProject } from './state'

export function useProjectPopup() {
  const menu = usePopup()
  const [project, select] = useState<Project>()
  const [dialog, show] = useState<'rename' | 'delete'>()
  const t = text.projects
  const p = project
  const open = (e: MouseEvent<HTMLElement>, project: Project) => {
    select(project)
    menu.open(e)
  }
  const content = p && <>
    {menu.render(<>
      <button className="item" onClick={() => openProject(p.id)}>{t.open}</button>
      <button className="item" onClick={() => show('rename')}>{t.rename}</button>
      <button className="item" onClick={() => void saveProject(p.id, { pinned: !p.pinned })}>{p.pinned ? t.unpin : t.pin}</button>
      <button className="item" onClick={() => void archiveProject(p, !p.archived)}>{p.archived ? text.archive.back : text.archive.put}</button>
      <button className="item danger" onClick={() => show('delete')}>{t.remove}</button>
    </>, p.name)}
    {dialog === 'rename' && <ProjectDialog old={p} onClose={() => show(undefined)} />}
    {dialog === 'delete' && <Ask title={t.removeAsk} about={t.removeAbout(p.name)} yes={t.remove} onYes={() => void deleteProject(p.id)} onClose={() => show(undefined)} />}
  </>
  return { open, content }
}
