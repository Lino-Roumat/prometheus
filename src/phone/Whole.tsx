// What fills the whole phone while there is no PC to show. The screens from the PC use these, and so does
// the page that comes with the app, see start.tsx. So nothing here may ask the PC for anything.

import type { ReactNode } from 'react'
import { text } from '../text'
import { Nano } from '../ui/Nano'
import type { Mood } from '../ui/Nano'
import { Button } from '../ui/parts'
import { app, tellApp } from './app'

const t = text.phone

export function Whole({ mood, title, about, alert, children, foot }: { mood: Mood; title: string; about: string; alert?: boolean; children: ReactNode; foot?: ReactNode }) {
  return (
    <>
      <div className="phone-page">
        <div className="hello"><Nano mood={mood} size={112} /><h1>{title}</h1><p className="muted" role={alert ? 'alert' : undefined}>{about}</p></div>
        {children}
      </div>
      {foot && <footer>{foot}</footer>}
    </>
  )
}

/** How a phone gets linked. `wrong` says why it isn't, when that is news. */
export function LinkPc({ wrong }: { wrong?: string }) {
  const steps = app ? t.link.inApp : t.link.inBrowser
  return (
    <div className="phone-whole">
      <Whole mood={wrong ? 'error' : 'ask'} title={t.link.title} about={wrong ?? t.link.about} alert={!!wrong}
        foot={app && <Button kind="main" onClick={() => tellApp({ do: 'scan' })}>{t.link.scan}</Button>}>
        <ol className="how">{steps.map((s) => <li key={s}>{s}</li>)}</ol>
      </Whole>
    </div>
  )
}

/** What to look at when the PC doesn't answer. */
export function Checks() {
  return (
    <section>
      <h2>{t.away.helps}</h2>
      <ul className="how">{(app ? t.away.checks : [...t.away.checks, t.away.tailscale]).map(([ask, say]) => <li key={ask}><b>{ask}</b><small>{say}</small></li>)}</ul>
    </section>
  )
}
