import { useState } from 'react'
import { shell } from './host'
import { attempt } from './store'
import { explain, text } from './text'
import type { Problem } from './types'
import { Nano } from './ui/Nano'
import { Ask, Button } from './ui/parts'

const t = text.stuck
const LATEST = 'https://github.com/Lino-Roumat/prometheus/releases/latest'

/** In place of everything else when the saved data could not be opened: what happened, and what can be done. */
export function Stuck({ problem }: { problem: Problem }) {
  const [asking, ask] = useState(false)
  const damaged = problem.code === 'nothing_to_restore'
  const newer = problem.code === 'newer_data'
  const { text: words, detail } = explain(problem)
  return (
    <>
      <div className="home stuck" role="alert">
        <Nano mood="error" size={104} />
        <h1>{damaged ? t.titles.damaged : newer ? t.titles.newer : t.titles.other}</h1>
        <p>{words}</p>
        {detail && <small className="muted">{detail}</small>}
        <div className="actions">
          {newer
            ? <Button kind="main" onClick={() => void attempt(shell('open_link', { url: LATEST }))}>{t.latest}</Button>
            : <Button kind="main" onClick={() => void attempt(shell('start_again'))}>{t.again}</Button>}
          <Button onClick={() => void attempt(shell('open_data'))}>{t.folder}</Button>
          {damaged && <Button onClick={() => ask(true)}>{t.fresh}</Button>}
        </div>
      </div>
      {asking && <Ask title={t.freshAsk} about={t.freshAbout} yes={t.fresh} onYes={() => void attempt(shell('start_fresh'))} onClose={() => ask(false)} />}
    </>
  )
}
