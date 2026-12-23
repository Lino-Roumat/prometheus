import { useState } from 'react'
import { call } from '../host'
import { attempt, goTo, openChat, openProject, putChat, refreshChats, set, useApp, get } from '../store'
import { text } from '../text'
import { useProjectPopup } from '../projects/ProjectPopup'
import { MoveDialog } from '../projects/Dialogs'
import { Picture } from '../projects/Picture'
import { byName } from '../projects/state'
import type { Chat } from '../types'
import { Icon, type IconName } from '../ui/Icon'
import { Logo } from '../ui/Nano'
import { Busy } from './Busy'
import { usePopup } from '../ui/Popup'
import { Ask, IconButton } from '../ui/parts'

const t = text.side

async function change(id: string, change: { title?: string; pinned?: boolean; projectId?: string }) {
  const chat = await attempt(call<Chat>('change_chat', { id, ...change }))
  if (chat) putChat(chat)
}

async function remove(id: string) {
  if (get().open?.chat.id === id) goTo('home')
  await attempt(call('delete_chat', { id }))
  set({ busy: get().busy.filter((b) => b !== id) })
  await refreshChats()
}

export function Row({ chat, when }: { chat: Chat; when?: string }) {
  const menu = usePopup()
  const current = useApp((s) => s.open?.chat.id === chat.id)
  const [naming, setNaming] = useState(false)
  const [asking, setAsking] = useState(false)
  const [moving, setMoving] = useState(false)
  const canMove = useApp((s) => s.projects.length > 0)

  const item = (name: string, icon: IconName, act: () => void, danger = false) => (
    <button type="button" className={danger ? 'item danger' : 'item'} onClick={act}><Icon name={icon} size={16} />{name}</button>
  )
  if (naming) {
    const done = (title: string) => {
      setNaming(false)
      if (title.trim() && title !== chat.title) void change(chat.id, { title })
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
    <div className={when ? 'project-chat-row' : 'chat-row'} data-current={current} onContextMenu={menu.open}>
      <button type="button" className={when ? undefined : 'chat-link'} aria-current={current ? 'page' : undefined} onClick={() => void openChat(chat.id)} onDoubleClick={() => setNaming(true)}>
        <span>{chat.title}</span>
        <Busy chat={chat.id} />
        {when && <small>{when}</small>}
      </button>
      {!when && <div className="popover"><IconButton icon="more" size={16} label={t.more(chat.title)} aria-expanded={menu.shown} onClick={menu.open} /></div>}
      {menu.shown && menu.render(<>
        {item(t.rename, 'pen', () => setNaming(true))}
        {item(chat.pinned ? t.unpin : t.pin, 'pin', () => void change(chat.id, { pinned: !chat.pinned }))}
        {canMove && item(text.projects.move, 'projects', () => setMoving(true))}
        {item(t.remove, 'close', () => setAsking(true), true)}
      </>)}
      {moving && <MoveDialog chat={chat} onMove={(projectId) => void change(chat.id, { projectId })} onClose={() => setMoving(false)} />}
      {asking && <Ask title={t.removeAsk} about={t.removeAbout(chat.title)} yes={t.remove} onYes={() => void remove(chat.id)} onClose={() => setAsking(false)} />}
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
  const group = (name: string, list: Chat[]) => list.length > 0 && (
    <section aria-label={name}>
      <h2>{name}</h2>
      {list.map((c) => <Row key={c.id} chat={c} />)}
    </section>
  )
  return (
    <nav className="side" aria-label={t.label}>
      {projectMenu.content}
      <div className="brand" data-tauri-drag-region><Logo />{text.app}</div>
      <button type="button" className="new-chat" onClick={() => goTo('home')}><Icon name="plus" />{t.newChat}</button>
      <div className="side-links">
        <button type="button" onClick={onSearch}><Icon name="search" />{t.search}</button>
        <button type="button" aria-current={view === 'projects' ? 'page' : undefined} onClick={() => goTo('projects')}><Icon name="projects" />{text.projects.title}</button>
      </div>
      <div className="chat-list">
        {pinned.length > 0 && (
          <section aria-label={text.projects.pinned}>
            <h2>{text.projects.pinned}</h2>
            {pinned.map((p) => (
              <div key={p.id} className="chat-row" data-current={p.id === projectId}>
                <button type="button" className="chat-link pinned-project" onContextMenu={e => projectMenu.open(e, p)} aria-current={p.id === projectId ? 'page' : undefined} onClick={() => openProject(p.id)}>
                  <Picture icon={p.icon} colour={p.colour} /><span>{p.name}</span>
                </button>
              </div>
            ))}
          </section>
        )}
        {group(t.pinned, chats.filter((c) => c.pinned))}
        {group(t.recent, chats.filter((c) => !c.pinned))}
        {!chats.length && <p className="muted">{t.empty}</p>}
      </div>
      <div className="side-links bottom">
        <button type="button" aria-current={view === 'settings' || view === 'memory' ? 'page' : undefined} onClick={() => goTo('settings')}><Icon name="gear" />{t.settings}</button>
      </div>
    </nav>
  )
}
