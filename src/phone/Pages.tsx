import { useState } from 'react'
import { set } from '../store'
import { text } from '../text'
import { Nano } from '../ui/Nano'
import { Button, Dialog } from '../ui/parts'
import { lastReached, now } from './door'
import { HomeScreen } from './HomeScreen'

const t = text.phone

/** Right after the code was scanned. */
export function Welcome() {
  return (
    <div className="phone-whole">
      <div className="phone-page">
        <div className="hello"><Nano mood="done" size={112} /><h1>{t.welcome.title}</h1><p className="muted">{t.welcome.about}</p></div>
        <HomeScreen />
      </div>
      <footer><Button kind="main" onClick={() => set({ welcome: false })}>{t.welcome.start}</Button></footer>
    </div>
  )
}

/** This phone was never added, or it was removed. */
export function Unknown({ codeOld }: { codeOld: boolean }) {
  return (
    <div className="phone-whole">
      <div className="phone-page">
        <div className="hello"><Nano mood={codeOld ? 'error' : 'ask'} size={112} /><h1>{t.unknown.title}</h1><p className="muted" role={codeOld ? 'alert' : undefined}>{codeOld ? t.unknown.codeOld : t.unknown.about}</p></div>
        <ol className="how">{t.unknown.steps.map((s) => <li key={s}>{s}</li>)}</ol>
      </div>
    </div>
  )
}

/** Over everything while the PC doesn't answer. What was open stays as it was underneath. */
export function Away() {
  const [last] = useState(lastReached)
  return (
    <Dialog title={t.away.title} className="phone-whole" onClose={() => {}} locked>
      <div className="phone-page">
        <div className="hello">
          <Nano mood="search" size={112} /><h1>{t.away.title}</h1><p className="muted">{t.away.about}</p>
          <p className="muted trying" role="status"><i className="busy" />{t.away.trying(last)}</p>
        </div>
        <section>
          <h2>{t.away.helps}</h2>
          <ul className="how">{t.away.checks.map(([ask, say]) => <li key={ask}><b>{ask}</b><small>{say}</small></li>)}</ul>
        </section>
      </div>
      <footer><Button kind="main" onClick={now}>{t.away.now}</Button></footer>
    </Dialog>
  )
}
