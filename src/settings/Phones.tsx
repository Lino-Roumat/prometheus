import { useCallback, useEffect, useState } from 'react'
import { shell } from '../host'
import { attempt, phoneWatchers } from '../store'
import { explain, text } from '../text'
import type { Phone, Phones as State, Reach } from '../types'
import { Icon } from '../ui/Icon'
import { Ask, Button, Switch } from '../ui/parts'
import { AddPhone } from './AddPhone'
import { Row } from './SettingsPage'

const t = text.phone.onPc
const TAILSCALE = 'https://tailscale.com/download/windows'

/** Everything about phones goes through one command, see `Ask` in phone/src/lib.rs. */
export const askPhones = <T = State>(what: { ask: string; [key: string]: unknown }) => attempt(shell<T>('phones', { what }))
const visit = (url: string) => void attempt(shell('open_link', { url }))

function usePhones() {
  const [state, setState] = useState<State | null>(null)
  const ask = useCallback(async (what: { ask: string; [key: string]: unknown }) => {
    const now = await askPhones(what)
    if (now) setState(now)
  }, [])
  useEffect(() => {
    const look = () => void ask({ ask: 'state' })
    // the person may have just installed something, or allowed it on a website
    const back = () => void ask({ ask: 'check' })
    look()
    phoneWatchers.add(look)
    window.addEventListener('focus', back)
    return () => {
      phoneWatchers.delete(look)
      window.removeEventListener('focus', back)
    }
  }, [ask])
  return { state, ask }
}

/** The next thing the person has to do before a phone can come in. */
function Step({ reach, onAgain }: { reach: Reach; onAgain: () => void }) {
  if (reach.state === 'missing') return <Row name={t.missing} about={t.missingAbout} lead={<Icon name="phone" />}><Button kind="main" onClick={() => visit(TAILSCALE)}>{t.get}</Button></Row>
  if (reach.state === 'signedOut') return <Row name={t.signedOut} about={t.signedOutAbout} lead={<Icon name="phone" />}><Button onClick={onAgain}>{t.again}</Button></Row>
  if (reach.state === 'allow') return <Row name={t.allow} about={t.allowAbout} lead={<Icon name="phone" />}><Button kind="main" onClick={() => visit(reach.url)}>{t.openPage}</Button></Row>
  if (reach.state !== 'trouble') return null
  const { text: words, detail } = explain(reach.problem)
  return <Row name={t.trouble} about={<>{words}{detail && <> {detail}</>}</>} lead={<Icon name="phone" />}><Button onClick={onAgain}>{t.again}</Button></Row>
}

function Known({ phone: p, onRemove }: { phone: Phone; onRemove: () => void }) {
  const [asking, setAsking] = useState(false)
  const name = p.name || t.unnamed
  const day = new Date(p.since).toLocaleDateString('en', { day: 'numeric', month: 'long' })
  return (
    <Row name={name} about={p.here ? t.here : t.since(day)} lead={<Icon name="phone" />}>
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
  const about = !s.on ? t.off : s.reach.state === 'ready' ? t.on : s.reach.state === 'starting' ? t.starting : t.notYet
  return (
    <>
      <Row name={t.use} about={about}><Switch label={t.use} on={s.on} disabled={turning} onChange={(on) => void turn(on)} /></Row>
      {s.on && (
        <>
          <Step reach={s.reach} onAgain={() => void ask({ ask: 'check' })} />
          {s.phones.map((p) => <Known key={p.id} phone={p} onRemove={() => void ask({ ask: 'remove', id: p.id })} />)}
          {s.reach.state === 'ready' && <Row name={t.add} about={t.addAbout}><Button kind="main" onClick={() => setAdding(true)}>{t.add}</Button></Row>}
          <Row name={t.awake} about={t.awakeAbout}><Switch label={t.awake} on={s.awake} onChange={(awake) => void ask({ ask: 'set', awake })} /></Row>
          <Row name={t.running} about={t.runningAbout}><Switch label={t.running} on={s.running} onChange={(running) => void ask({ ask: 'set', running })} /></Row>
        </>
      )}
      {adding && <AddPhone state={s} onClose={() => setAdding(false)} />}
    </>
  )
}
