import type { MouseEvent } from 'react'
import { Picture } from '../projects/Picture'
import { openProject, useApp } from '../store'
import { text } from '../text'
import { useTree } from '../threads/Threads'
import type { Project } from '../types'
import { IconButton } from '../ui/parts'
import { BusyProject } from './Busy'
import { Row } from './Row'

const t = text.threads
/** More than this, and the other chats would be far away. The page of the project has them all. */
const SHORT = 10

function Tree({ project: p }: { project: Project }) {
  const all = useTree(p.id)
  const open = useApp((s) => s.open?.chat.id)
  const shown = all.filter((x, n) => n < SHORT || x.chat.id === open)
  return (
    <div className="tree" role="group" aria-label={t.tree(p.name)}>
      {shown.map((x) => <Row key={x.chat.id} chat={x.chat} depth={x.depth} />)}
      {shown.length < all.length && <button type="button" className="quiet" onClick={() => openProject(p.id)}>{t.all(all.length)}</button>}
    </div>
  )
}

/** A project in the list of chats, with its conversations under it while the person works there. */
export function ProjectRow({ project: p, open, onOpen, onMenu }: { project: Project; open?: boolean; onOpen: (open: boolean) => void; onMenu: (e: MouseEvent<HTMLElement>, p: Project) => void }) {
  const page = useApp((s) => s.view === 'project' && s.projectId === p.id)
  const inside = useApp((s) => s.projectId === p.id || s.open?.chat.projectId === p.id)
  const some = useApp((s) => s.chats.some((c) => c.projectId === p.id && !c.archived))
  const unfolded = some && (open ?? inside)
  return (
    <>
      <div className="chat-row project-row" data-current={page}>
        <button type="button" className="chat-link pinned-project" onContextMenu={(e) => onMenu(e, p)} aria-current={page ? 'page' : undefined} onClick={() => openProject(p.id)}>
          <Picture icon={p.icon} colour={p.colour} /><span>{p.name}</span>{!unfolded && <BusyProject id={p.id} />}
        </button>
        {some && <IconButton icon={unfolded ? 'down' : 'right'} size={16} label={(unfolded ? t.fold : t.unfold)(p.name)} aria-expanded={unfolded} onClick={() => onOpen(!unfolded)} />}
      </div>
      {unfolded && <Tree project={p} />}
    </>
  )
}
