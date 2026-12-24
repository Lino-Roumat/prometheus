import { useState } from 'react'
import { onPhone } from '../phone/on'
import { goTo, openChat, openProject, useApp } from '../store'
import { text } from '../text'
import { useProjectPopup } from '../projects/ProjectPopup'
import { Picture } from '../projects/Picture'
import { byName } from '../projects/state'
import type { Chat, Project } from '../types'
import { Icon } from '../ui/Icon'
import { Logo } from '../ui/Nano'
import { IconButton } from '../ui/parts'
import { Busy, BusyProject } from './Busy'
import { changeChat, useChatMenu } from './ChatMenu'
import { recent } from './recent'

const t = text.side

function Row({ chat }: { chat: Chat }) {
  const [naming, setNaming] = useState(false)
  const menu = useChatMenu(chat, () => setNaming(true))
  const current = useApp((s) => s.open?.chat.id === chat.id)
  if (naming) {
    const done = (title: string) => {
      setNaming(false)
      if (title.trim() && title !== chat.title) void changeChat(chat.id, { title })
    }
    return (
      <input
        className="rename" aria-label={t.name} defaultValue={chat.title} autoFocus maxLength={120}
        onFocus={(e) => e.target.select()} onBlur={(e) => done(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter') e.currentTarget.blur()
          if (e.key === 'Escape') setNaming(false)
        }}
      />
    )
  }
  return (
    <div className="chat-row" data-current={current} onContextMenu={menu.open}>
      <button type="button" className="chat-link" aria-current={current ? 'page' : undefined} onClick={() => void openChat(chat.id)} onDoubleClick={() => !onPhone && setNaming(true)}>
        <span>{chat.title}</span>
        <Busy chat={chat.id} />
      </button>
      {!onPhone && <div className="popover"><IconButton icon="more" size={16} label={t.more(chat.title)} aria-expanded={menu.shown} onClick={menu.open} /></div>}
      {menu.content}
    </div>
  )
}

export function Sidebar({ onSearch }: { onSearch: () => void }) {
  const projectMenu = useProjectPopup()
  const chats = useApp((s) => s.chats)
  const view = useApp((s) => s.view)
  const projects = useApp((s) => s.projects)
  const projectId = useApp((s) => s.projectId)
  const pinned = projects.filter((p) => p.pinned).sort(byName)
  const project = (p: Project) => (
    <div key={p.id} className="chat-row" data-current={p.id === projectId}>
      <button type="button" className="chat-link pinned-project" onContextMenu={e => projectMenu.open(e, p)} aria-current={p.id === projectId ? 'page' : undefined} onClick={() => openProject(p.id)}>
        <Picture icon={p.icon} colour={p.colour} /><span>{p.name}</span><BusyProject id={p.id} />
      </button>
    </div>
  )
  const group = (name: string, list: Chat[]) => list.length > 0 && (
    <section aria-label={name}>
      <h2>{name}</h2>
      {list.map((c) => {
        // a project is where its main chat is
        const p = c.main && projects.find((p) => p.id === c.projectId)
        return p ? project(p) : <Row key={c.id} chat={c} />
      })}
    </section>
  )
  return (
    <nav className="side" aria-label={t.label}>
      {projectMenu.content}
      <div className="brand" data-tauri-drag-region><Logo />{text.app}</div>
      <button type="button" className="new-chat" onClick={() => goTo('home')}><Icon name="plus" />{t.newChat}</button>
      <div className="side-links">
        <button type="button" onClick={onSearch}><Icon name="search" />{t.search}</button>
        <button type="button" data-tour="projects" aria-current={view === 'projects' ? 'page' : undefined} onClick={() => goTo('projects')}><Icon name="projects" />{text.projects.title}</button>
        <button type="button" aria-current={view === 'creations' ? 'page' : undefined} onClick={() => goTo('creations')}><Icon name="creations" />{text.creations.title}</button>
      </div>
      <div className="chat-list">
        {pinned.length > 0 && (
          <section aria-label={text.projects.pinned}>
            <h2>{text.projects.pinned}</h2>
            {pinned.map(project)}
          </section>
        )}
        {group(t.pinned, chats.filter((c) => c.pinned))}
        {group(t.recent, recent(chats).filter((c) => !c.pinned && !(c.main && pinned.some((p) => p.id === c.projectId))))}
        {!chats.length && <p className="muted">{t.empty}</p>}
      </div>
      <div className="side-links bottom">
        {onPhone && (
          <button type="button" className="this-pc" onClick={() => goTo('settings')}>
            <Icon name="pc" /><span>{text.phone.pc}<small className="muted">{text.phone.connected}</small></span><i />
          </button>
        )}
        <button type="button" aria-current={view === 'settings' || view === 'memory' ? 'page' : undefined} onClick={() => goTo('settings')}><Icon name="gear" />{t.settings}</button>
      </div>
    </nav>
  )
}
