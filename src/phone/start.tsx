// The page that comes with the app itself, for when no PC can show one: before the phone is linked, and when
// the PC doesn't answer the very first time. What follows the "#" says which, see Screen.kt in android/.

import '@fontsource-variable/host-grotesk'
import '@fontsource-variable/inter'
import { useState, type ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import { explain, text } from '../text'
import { Button } from '../ui/parts'
import '../ui/tokens.css'
import '../ui/parts.css'
import './phone.css'
import './pages.css'
import { tellApp } from './app'
import { Checks, LinkPc, Whole } from './Whole'

const t = text.phone

function NoAnswer() {
  const [trying, setTrying] = useState(false)
  const again = () => {
    setTrying(true)
    tellApp({ do: 'again' })
  }
  return (
    <div className="phone-whole">
      <Whole mood="search" title={t.away.title} about={t.away.first} alert
        foot={<><Button kind="main" disabled={trying} onClick={again}>{trying ? t.away.asking : t.away.now}</Button><Button onClick={() => tellApp({ do: 'scan' })}>{t.link.scan}</Button></>}>
        <Checks />
      </Whole>
    </div>
  )
}

const dark = matchMedia('(prefers-color-scheme: dark)')
function look() {
  document.documentElement.dataset.theme = dark.matches ? 'dark' : 'light'
  tellApp({ do: 'look', paper: getComputedStyle(document.documentElement).getPropertyValue('--bg'), dark: dark.matches })
}
look()
dark.addEventListener('change', look)
const pages: Record<string, ReactNode> = {
  '#away': <NoAnswer />,
  '#old': <LinkPc wrong={explain({ code: 'phone_code' }).text} />,
  '#unknown': <LinkPc wrong={t.link.unknown} />,
}
createRoot(document.getElementById('root')!).render(pages[location.hash] ?? <LinkPc />)
