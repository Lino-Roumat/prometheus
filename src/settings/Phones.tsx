import { useCallback, useEffect, useState } from 'react'
import { shell } from '../host'
import { phoneWatchers } from '../ears'
import { attempt } from '../store'
import { explain, text } from '../text'
import type { Phone, Phones as State } from '../phone/types'
import type { Problem } from '../types'
import { Icon } from '../ui/Icon'
import { Ask, Button, Switch } from '../ui/parts'
import { AddPhone } from './AddPhone'
import { Row } from './SettingsPage'

const t = text.phone.onPc

/** Everything about phones goes through one command, see `Ask` in phone/src/lib.rs. */
export const askPhones = <T = State>(what: { ask: string; [key: string]: unknown }) => attempt(shell<T>('phones', { what }))

function usePhones() {
  const [state, setState] = useState<State | null>(null)
  const ask = useCallback(async (what: { ask: string; [key: string]: unknown }) => {
    const now = await askPhones(what)
    if (now) setState(now)
  }, [])
  useEffect(() => {
    const look = () => void ask({ ask: 'state' })
    look()
    phoneWatchers.add(look)
    return () => void phoneWatchers.delete(look)
  }, [ask])
  return { state, ask }
}

function Trouble({ problem, onAgain }: { problem: Problem; onAgain: () => void }) {
  const { text: words, detail } = explain(problem)
  return <Row name={t.trouble} about={<>{words}{detail && <> {detail}</>}</>} lead={<Icon name="phone" />}><Button onClick={onAgain}>{t.again}</Button></Row>
}

function Known({ phone: p, onRemove }: { phone: Phone; onRemove: () => void }) {
  const [asking, setAsking] = useState(false)
  const name = p.name || t.unnamed
  const day = new Date(p.since).toLocaleDateString('en', { day: 'numeric', month: 'long' })
  return (
    <Row name={name} about={!p.app ? t.old : p.here ? t.here : t.since(day)} lead={<Icon name="phone" />}>
      <Button aria-label={t.removeAsk(name)} onClick={() => setAsking(true)}>{t.remove}</Button>
      {asking && <Ask title={t.removeAsk(name)} about={t.removeAbout} yes={t.remove} onYes={onRemove} onClose={() => setAsking(false)} />}
    </Row>
  )
}

/** Letting the person's own phones use this Prometheus. */
export function PhoneSettings() {
  const { state: s, ask } = usePhones()
  const [turning, setTurning] = useState(false)
  const [adding, setAdding] = useState(false)
  if (!s) return null
  const turn = async (on: boolean) => {
    setTurning(true)
    await ask({ ask: 'set', on })
    setTurning(false)
  }
  const add = <Row name={t.add} about={t.addAbout}><Button kind="main" onClick={() => setAdding(true)}>{t.add}</Button></Row>
  const about = !s.on ? t.off : s.reach.state === 'starting' ? t.starting : t.on
  return (
    <>
      <Row name={t.use} about={about}><Switch label={t.use} on={s.on} disabled={turning} onChange={(on) => void turn(on)} /></Row>
      {/* adding the first phone turns it on */}
      {!s.on && !s.phones.length && add}
      {s.on && (
        <>
          {s.reach.state === 'trouble' && <Trouble problem={s.reach.problem} onAgain={() => void ask({ ask: 'check' })} />}
          {s.phones.map((p) => <Known key={p.id} phone={p} onRemove={() => void ask({ ask: 'remove', id: p.id })} />)}
          {add}
          <Row name={t.awake} about={t.awakeAbout}><Switch label={t.awake} on={s.awake} onChange={(awake) => void ask({ ask: 'set', awake })} /></Row>
          <Row name={t.running} about={t.runningAbout}><Switch label={t.running} on={s.running} onChange={(running) => void ask({ ask: 'set', running })} /></Row>
        </>
      )}
      {adding && <AddPhone state={s} ask={ask} onClose={() => setAdding(false)} />}
    </>
  )
}
