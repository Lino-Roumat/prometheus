import { useState } from 'react'
import { ArchivePage } from '../archive/ArchivePage'
import { CreationsPage } from '../creations/CreationsPage'
import { MemoryPage } from '../memory/MemoryPage'
import { Notice } from '../Notice'
import { PanelButton } from '../panel/Panel'
import { toggle, useShownFor } from '../panel/state'
import { ProjectMenu } from '../projects/ProjectMenu'
import { ProjectsPage } from '../projects/ProjectsPage'
import { projectOf } from '../projects/state'
import { SettingsPage } from '../settings/SettingsPage'
import { useChatMenu } from '../sidebar/ChatMenu'
import { Search } from '../sidebar/Search'
import { Sidebar } from '../sidebar/Sidebar'
import { Talk } from '../split/Talk'
import { goTo, openProject, useApp } from '../store'
import { Stuck } from '../Stuck'
import { text } from '../text'
import { nameOf } from '../threads/state'
import { Tour } from '../tour/Tour'
import type { Chat } from '../types'
import { useLeaving } from '../updates/restart'
import { Dialog, IconButton } from '../ui/parts'
import { useBack } from './back'
import { Away, Unknown, Updating, Welcome } from './Pages'
import { PhoneHome } from './PhoneHome'
import { PhoneProject } from './PhoneProject'

const t = text.phone

/** What the open chat holds. The back button leaves it. */
function PanelWay() {
  useBack(useShownFor() !== null, toggle)
  return <PanelButton />
}

/** The name of a chat, under the project it is in. */
function ChatBar({ chat }: { chat: Chat }) {
  const project = useApp((s) => projectOf(s, chat.projectId))
  const menu = useChatMenu(chat)
  return (
    <>
      <div className="bar-title">
        {project && <button type="button" onClick={() => openProject(project.id)}>{project.name}</button>}
        <h1>{nameOf(chat)}</h1>
      </div>
      <PanelWay />
      <IconButton icon="more" size={22} label={t.chatOptions} aria-expanded={menu.shown} onClick={menu.open} />
      {menu.content}
    </>
  )
}

function Bar({ onMenu, onSearch }: { onMenu: () => void; onSearch: () => void }) {
  const view = useApp((s) => s.view)
  const chat = useApp((s) => s.open?.chat)
  const project = useApp((s) => projectOf(s, s.projectId))
  const up = view === 'project' ? () => goTo('projects') : view === 'memory' || view === 'archive' ? () => goTo('settings') : view === 'home' && project ? () => openProject(project.id) : null
  return (
    <header className="topbar">
      {up ? <IconButton icon="back" size={22} label={t.back} onClick={up} /> : <IconButton icon="menu" size={22} label={t.openMenu} onClick={onMenu} />}
      {view === 'chat' && chat ? <ChatBar key={chat.id} chat={chat} /> : view === 'home' && project ? <div className="bar-title"><span>{project.name}</span><h1>{text.threads.new}</h1></div> : <span className="space" />}
      {view === 'project' && project && <ProjectMenu key={project.id} project={project} />}
      {view === 'home' && !project && <IconButton icon="search" size={22} label={text.side.search} onClick={onSearch} />}
    </header>
  )
}

/** The list of chats comes in from the side, and leaves with the first thing that is chosen. */
function Drawer({ onSearch, onClose }: { onSearch: () => void; onClose: () => void }) {
  return (
    <Dialog title={text.side.label} className="drawer" onClose={onClose}>
      <div onClick={(e) => {
        const at = e.target as Element
        // not what is chosen in a menu over the list
        if (at.closest('button') && at.closest('dialog')?.classList.contains('drawer')) onClose()
      }}>
        <Sidebar onSearch={onSearch} />
        <IconButton icon="close" size={22} label={text.close} />
      </div>
    </Dialog>
  )
}

/** The same Prometheus, laid out for a phone. */
export function PhoneApp() {
  const view = useApp((s) => s.view)
  const ready = useApp((s) => s.ready)
  const stuck = useApp((s) => s.stuck)
  const welcome = useApp((s) => s.welcome)
  const away = useApp((s) => s.away) || stuck?.code === 'pc_away'
  const leaving = useLeaving()
  const [open, setOpen] = useState<'menu' | 'search' | null>(null)

  if (stuck?.code === 'phone_unknown' || stuck?.code === 'phone_code') return <Unknown codeOld={stuck.code === 'phone_code'} />
  if (!ready) return <div className="app"><main>{stuck && !away && <Stuck problem={stuck} />}</main>{away && <Away />}</div>
  if (welcome) return <><Welcome />{away && <Away />}</>
  return (
    <div className="app">
      <main>
        <Bar onMenu={() => setOpen('menu')} onSearch={() => setOpen('search')} />
        {view === 'home' && <PhoneHome />}
        {view === 'chat' && <Talk />}
        {view === 'projects' && <ProjectsPage />}
        {view === 'project' && <PhoneProject />}
        {view === 'creations' && <CreationsPage />}
        {view === 'settings' && <SettingsPage />}
        {view === 'memory' && <MemoryPage />}
        {view === 'archive' && <ArchivePage />}
      </main>
      {open === 'menu' && <Drawer onSearch={() => setOpen('search')} onClose={() => setOpen((o) => (o === 'menu' ? null : o))} />}
      {open === 'search' && <Search onClose={() => setOpen(null)} />}
      <Notice />
      <Tour />
      {leaving ? <Updating /> : away && <Away />}
    </div>
  )
}
