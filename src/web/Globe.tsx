import { choose, useApp, webOn } from '../store'
import { text } from '../text'
import { IconButton } from '../ui/parts'
import './web.css'

const t = text.web

/** Turns web search on or off for one chat. Its shade shows which. */
export function Globe() {
  const on = useApp(webOn)
  return <IconButton className="globe" icon="globe" aria-label={t.title} aria-pressed={on} title={on ? t.isOn : t.isOff} label={t.title} onClick={() => void choose({ web: !on })} />
}
