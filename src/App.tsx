import { useEffect, useState } from 'react'
import { ChatPage } from './chat/ChatPage'
import { Home } from './Home'
import { shell } from './host'
import { SettingsPage } from './settings/SettingsPage'
import { MemoryPage } from './memory/MemoryPage'
import { Panel, PanelButton } from './panel/Panel'
import { ProjectPage } from './projects/ProjectPage'
import { ProjectsPage } from './projects/ProjectsPage'
import { projectOf } from './projects/state'
import { Search } from './sidebar/Search'
import { Sidebar } from './sidebar/Sidebar'
import { Stuck } from './Stuck'
import { goTo, lookForModels, openProject, set, useApp } from './store'
import { explain, text } from './text'
import { Icon } from './ui/Icon'
import { IconButton } from './ui/parts'

function useLook() {
  const { theme = 'windows', size = 'medium', animate = true } = useApp((s) => s.settings)
  useEffect(() => {
    const dark = matchMedia('(prefers-color-scheme: dark)')
    const apply = () => {
      const root = document.documentElement.dataset
      root.theme = theme === 'windows' ? (dark.matches ? 'dark' : 'light') : theme
      root.size = size
      root.still = String(!animate)
    }
    apply()
    dark.addEventListener('change', apply)
    return () => dark.removeEventListener('change', apply)
  }, [theme, size, animate])
}

function Title() {
  const title = useApp((s) => (s.view === 'chat' ? s.open?.chat.title : '')) ?? ''
  const inMemory = useApp((s) => s.view === 'memory')
  const project = useApp((s) => projectOf(s, s.view === 'chat' ? s.open?.chat.projectId : s.projectId))
  if (inMemory) {
    return (
      <div className="topbar-title crumb" data-tauri-drag-region>
        <button type="button" onClick={() => goTo('settings')}>{text.settings.title}</button>
        <Icon name="right" size={16} />
        <span data-tauri-drag-region>{text.memory.title}</span>
      </div>
    )
  }
  if (!project) return <div className="topbar-title" data-tauri-drag-region>{title}</div>
  return (
    <div className="topbar-title crumb" data-tauri-drag-region>
      {title
        ? <button type="button" onClick={() => openProject(project.id)}>{project.name}</button>
        : <button type="button" onClick={() => goTo('projects')}>{text.projects.title}</button>}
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
      {inChat && <PanelButton />}
      <div className="window-buttons">
        <IconButton icon="minimize" size={16} label={text.minimize} onClick={() => void shell('minimize')} />
        <IconButton icon="maximize" size={16} label={text.maximize} onClick={() => void shell('maximize')} />
        <IconButton icon="close" size={16} label={text.close} onClick={() => void shell('close')} />
      </div>
    </header>
  )
}

function Notice() {
  const notice = useApp((s) => s.notice)
  if (!notice) return null
  const { text: words, detail } = explain(notice)
  return (
    <div className="notice" role="alert">
      <div>{words}{detail && <small>{detail}</small>}</div>
      <IconButton icon="close" size={16} label={text.close} onClick={() => set({ notice: null })} />
    </div>
  )
}

export function App() {
  useLook()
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
        {view === 'chat' && <div className="beside"><div className="talk"><ChatPage /></div><Panel /></div>}
        {view === 'projects' && <ProjectsPage />}
        {view === 'project' && <ProjectPage />}
        {view === 'settings' && <SettingsPage />}
        {view === 'memory' && <MemoryPage />}
      </main>
      {searching && <Search onClose={() => setSearching(false)} />}
      <Notice />
    </div>
  )
}
