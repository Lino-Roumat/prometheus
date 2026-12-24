import { choose, chosenModel, webOn } from '../chosen'
import { useApp } from '../store'
import { text } from '../text'
import { IconButton } from '../ui/parts'
import './web.css'

const t = text.web

/** Turns web search on or off for one chat. Its shade shows which. */
export function Globe() {
  const wanted = useApp(webOn)
  const can = useApp((s) => chosenModel(s)?.tools ?? true)
  const on = wanted && can
  return <IconButton className="globe" icon="globe" label={t.title} title={!can ? t.cannot : on ? t.isOn : t.isOff} aria-pressed={on} disabled={!can} onClick={() => void choose({ web: !wanted })} />
}
