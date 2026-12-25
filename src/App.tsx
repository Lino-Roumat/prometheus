import { useEffect, useState } from 'react'
import { ArchivePage } from './archive/ArchivePage'
import { CreationsPage } from './creations/CreationsPage'
import { useAnswering } from './creations/state'
import { useTryingOut } from './panel/tryOut'
import { Home } from './Home'
import { shell } from './host'
import { SettingsPage } from './settings/SettingsPage'
import { MemoryPage } from './memory/MemoryPage'
import { Notice } from './Notice'
import { PanelButton } from './panel/Panel'
import { onPhone } from './phone/on'
import { PhoneApp } from './phone/PhoneApp'
import { ProjectPage } from './projects/ProjectPage'
import { ProjectsPage } from './projects/ProjectsPage'
import { projectOf } from './projects/state'
import { Search } from './sidebar/Search'
import { Sidebar } from './sidebar/Sidebar'
import { SplitButton } from './split/SplitButton'
import { Talk } from './split/Talk'
import { Stuck } from './Stuck'
import { goTo, lookForModels, openProject, useApp } from './store'
import { text } from './text'
import { nameOf } from './threads/state'
import { Tour } from './tour/Tour'
import { Icon } from './ui/Icon'
import { IconButton } from './ui/parts'
import { useLook } from './ui/look'
import { UpdateButton } from './updates/UpdateButton'

function Title() {
  // beside each other, every conversation has its name above it
  const title = useApp((s) => (s.view === 'chat' && s.open ? (s.split.length ? '' : nameOf(s.open.chat)) : s.view === 'home' && s.projectId ? text.threads.new : ''))
  const split = useApp((s) => s.view === 'chat' && s.split.length > 0)
  const inSettings = useApp((s) => (s.view === 'memory' ? text.memory.title : s.view === 'archive' ? text.archive.title : null))
  const project = useApp((s) => projectOf(s, s.view === 'chat' ? s.open?.chat.projectId : s.projectId))
  if (inSettings) {
    return (
      <div className="topbar-title crumb" data-tauri-drag-region>
        <button type="button" onClick={() => goTo('settings')}>{text.settings.title}</button>
        <Icon name="right" size={16} />
        <span data-tauri-drag-region>{inSettings}</span>
      </div>
    )
  }
  if (!project) return <div className="topbar-title" data-tauri-drag-region>{title}</div>
  const toProject = <button type="button" onClick={() => openProject(project.id)}>{project.name}</button>
  if (split) return <div className="topbar-title crumb" data-tauri-drag-region>{toProject}</div>
  return (
    <div className="topbar-title crumb" data-tauri-drag-region>
      {title ? toProject : <button type="button" onClick={() => goTo('projects')}>{text.projects.title}</button>}
      <Icon name="right" size={16} />
      <span data-tauri-drag-region>{title || project.name}</span>
    </div>
  )
}

function TopBar() {
  const inChat = useApp((s) => s.view === 'chat')
  return (
    <header className="topbar">
      <Title />
      {inChat && <><SplitButton /><PanelButton /></>}
      <UpdateButton />
      <div className="window-buttons">
        <IconButton icon="minimize" size={16} label={text.minimize} onClick={() => void shell('minimize')} />
        <IconButton icon="maximize" size={16} label={text.maximize} onClick={() => void shell('maximize')} />
        <IconButton icon="close" size={16} label={text.close} onClick={() => void shell('close')} />
      </div>
    </header>
  )
}

export function App() {
  useLook()
  useAnswering()
  useTryingOut()
  return onPhone ? <PhoneApp /> : <Window />
}

/** Prometheus in its own window, on the PC. */
function Window() {
  const view = useApp((s) => s.view)
  const ready = useApp((s) => s.ready)
  const stuck = useApp((s) => s.stuck)
  const [searching, setSearching] = useState(false)

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (!e.ctrlKey || e.altKey || e.shiftKey) return
      if (e.key === 'n') goTo('home')
      else if (e.key === 'k') setSearching(true)
      else return
      e.preventDefault()
    }
    // a model app may have been opened or closed meanwhile
    const focus = () => void lookForModels()
    // a file dropped beside the message box must not replace the whole screen
    const stay = (e: DragEvent) => e.preventDefault()
    document.addEventListener('keydown', key)
    window.addEventListener('focus', focus)
    document.addEventListener('dragover', stay)
    document.addEventListener('drop', stay)
    return () => {
      document.removeEventListener('keydown', key)
      window.removeEventListener('focus', focus)
      document.removeEventListener('dragover', stay)
      document.removeEventListener('drop', stay)
    }
  }, [])

  // the window can always be moved and closed, even when the saved data could not be opened
  if (!ready) return <div className="app"><main><TopBar />{stuck && <Stuck problem={stuck} />}</main><Notice /></div>
  return (
    <div className="app">
      <Sidebar onSearch={() => setSearching(true)} />
      <main>
        <TopBar />
        {view === 'home' && <Home />}
        {view === 'chat' && <Talk />}
        {view === 'projects' && <ProjectsPage />}
        {view === 'project' && <ProjectPage />}
        {view === 'creations' && <CreationsPage />}
        {view === 'settings' && <SettingsPage />}
        {view === 'memory' && <MemoryPage />}
        {view === 'archive' && <ArchivePage />}
      </main>
      {searching && <Search onClose={() => setSearching(false)} />}
      <Notice />
      <Tour />
    </div>
  )
}
