import { useEffect, useRef, useState } from 'react'
import { explain, text } from '../text'
import type { PhoneCode, Phones } from '../phone/types'
import { Nano } from '../ui/Nano'
import { Button, Dialog } from '../ui/parts'
import { askPhones } from './Phones'

const t = text.phone.onPc

/** Always dark on white, with room around it: cameras need both, whatever the theme. */
function Drawn({ code }: { code: PhoneCode }) {
  const whole = code.size + 8
  return (
    <svg className="phone-code" role="img" aria-label={t.code} viewBox={`-4 -4 ${whole} ${whole}`} shapeRendering="crispEdges">
      <path fill="#101012" d={code.path} />
    </svg>
  )
}

/** Shows the code a phone scans, until it did. Turns the line on when it was off, and off again when no phone came. */
export function AddPhone({ state, ask, onClose }: { state: Phones; ask: (what: { ask: string; on?: boolean }) => Promise<void>; onClose: () => void }) {
  const [code, setCode] = useState<PhoneCode | null>(null)
  const [over, setOver] = useState(false)
  const before = useRef(state)
  const added = state.phones.find((p) => !before.current.phones.some((b) => b.id === p.id && b.since === p.since))
  const came = useRef(false)
  came.current ||= !!added
  const ready = state.reach.state === 'ready'

  const get = async () => {
    setOver(false)
    setCode(await askPhones<PhoneCode>({ ask: 'add' }))
  }
  useEffect(() => {
    const wasOff = !before.current.on
    if (wasOff) void ask({ ask: 'set', on: true })
    return () => void ask(wasOff && !came.current ? { ask: 'set', on: false } : { ask: 'cancel' })
  }, [ask])
  useEffect(() => {
    if (ready && !came.current) void get()
  }, [ready])
  useEffect(() => {
    if (!code) return
    const timer = setTimeout(() => setOver(true), code.lasts * 1000)
    return () => clearTimeout(timer)
  }, [code])

  return (
    <Dialog title={t.add} onClose={onClose} className="add-phone">
      <h2>{added ? t.added(added.name || t.unnamed) : t.add}</h2>
      {added ? (
        <div className="added" role="status"><Nano mood="done" size={104} /><p className="muted">{t.addedAbout}</p></div>
      ) : (
        <div className="scan">
          {code && !over ? <Drawn code={code} /> : (
            <div className="phone-code over">
              {over && <><p>{t.codeOver}</p><Button onClick={() => void get()}>{t.newCode}</Button></>}
              {state.reach.state === 'trouble' && <p role="alert">{explain(state.reach.problem).text}</p>}
              {state.reach.state === 'starting' && <p className="muted" role="status">{t.starting}</p>}
            </div>
          )}
          <div>
            <ol>{t.steps.map(([name, about]) => <li key={name}><b>{name}</b><span className="muted">{about}</span></li>)}</ol>
            <p className="muted">{t.lasts}</p>
          </div>
        </div>
      )}
      <div className="actions"><Button kind={added ? 'main' : 'soft'} onClick={onClose}>{added ? t.done : text.cancel}</Button></div>
    </Dialog>
  )
}
