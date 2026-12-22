import { useEffect, useState } from 'react'
import { ChatPage } from './chat/ChatPage'
import { Home } from './Home'
import { shell } from './host'
import { SettingsPage } from './settings/SettingsPage'
import { Panel, PanelButton } from './panel/Panel'
import { Search } from './sidebar/Search'
import { Sidebar } from './sidebar/Sidebar'
import { goTo, lookForModels, set, useApp } from './store'
import { explain, text } from './text'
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

function TopBar() {
  const inChat = useApp((s) => s.view === 'chat')
  const title = useApp((s) => (s.view === 'chat' ? s.open?.chat.title : '')) ?? ''
  return (
    <header className="topbar">
      <div className="topbar-title" data-tauri-drag-region>{title}</div>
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
  if (!ready) return <main><TopBar /><Notice /></main>
  return (
    <div className="app">
      <Sidebar onSearch={() => setSearching(true)} />
      <main>
        <TopBar />
        {view === 'home' && <Home />}
        {view === 'chat' && <div className="beside"><div className="talk"><ChatPage /></div><Panel /></div>}
        {view === 'settings' && <SettingsPage />}
      </main>
      {searching && <Search onClose={() => setSearching(false)} />}
      <Notice />
    </div>
  )
}
