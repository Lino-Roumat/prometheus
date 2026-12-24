import { useState } from 'react'
import { ArchiveLink } from '../archive/ArchivePage'
import { listed } from '../archive/listed'
import { onPhone } from '../phone/on'
import { goTo, useApp } from '../store'
import { text } from '../text'
import { useProjectPopup } from '../projects/ProjectPopup'
import { byName } from '../projects/state'
import type { Project } from '../types'
import { Icon } from '../ui/Icon'
import { Logo } from '../ui/Nano'
import { ProjectRow } from './ProjectRow'
import { entries } from './recent'
import { Row } from './Row'

const t = text.side

export function Sidebar({ onSearch }: { onSearch: () => void }) {
  const projectMenu = useProjectPopup()
  const chats = useApp((s) => listed(s).chats)
  const view = useApp((s) => s.view)
  const projects = useApp((s) => listed(s).projects)
  // what the person folded or unfolded stays that way
  const [folds, setFolds] = useState<Record<string, boolean>>({})
  const pinned = projects.filter((p) => p.pinned).sort(byName)
  const pinnedChats = chats.filter((c) => c.pinned && !c.main)
  const recent = entries(chats, projects)
  const project = (p: Project) => <ProjectRow key={p.id} project={p} open={folds[p.id]} onOpen={(open) => setFolds({ ...folds, [p.id]: open })} onMenu={projectMenu.open} />
  return (
    <nav className="side" aria-label={t.label}>
      {projectMenu.content}
      <div className="brand" data-tauri-drag-region><Logo />{text.app}</div>
      <button type="button" className="new-chat" onClick={() => goTo('home')}><Icon name="plus" />{t.newChat}</button>
      <div className="side-links">
        <button type="button" onClick={onSearch}><Icon name="search" />{t.search}</button>
        <button type="button" aria-current={view === 'projects' ? 'page' : undefined} onClick={() => goTo('projects')}><Icon name="projects" />{text.projects.title}</button>
        <button type="button" aria-current={view === 'creations' ? 'page' : undefined} onClick={() => goTo('creations')}><Icon name="creations" />{text.creations.title}</button>
      </div>
      <div className="chat-list">
        {pinned.length > 0 && (
          <section aria-label={text.projects.pinned}>
            <h2>{text.projects.pinned}</h2>
            {pinned.map(project)}
          </section>
        )}
        {pinnedChats.length > 0 && <section aria-label={t.pinned}><h2>{t.pinned}</h2>{pinnedChats.map((c) => <Row key={c.id} chat={c} />)}</section>}
        {recent.length > 0 && (
          <section aria-label={t.recent}>
            <h2>{t.recent}</h2>
            {recent.map((x) => ('project' in x ? project(x.project) : <Row key={x.chat.id} chat={x.chat} />))}
          </section>
        )}
        {!chats.length && <p className="muted">{t.empty}</p>}
        <ArchiveLink of="chats" />
      </div>
      <div className="side-links bottom">
        {onPhone && (
          <button type="button" className="this-pc" onClick={() => goTo('settings')}>
            <Icon name="pc" /><span>{text.phone.pc}<small className="muted">{text.phone.connected}</small></span><i />
          </button>
        )}
        <button type="button" aria-current={view === 'settings' || view === 'memory' || view === 'archive' ? 'page' : undefined} onClick={() => goTo('settings')}><Icon name="gear" />{t.settings}</button>
      </div>
    </nav>
  )
}
