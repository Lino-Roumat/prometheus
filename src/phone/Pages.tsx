import { useEffect, useState } from 'react'
import { set, useApp } from '../store'
import { explain, text } from '../text'
import { Button, Dialog } from '../ui/parts'
import { lastReached, now } from './door'
import { HomeScreen } from './HomeScreen'
import { Checks, LinkPc, Whole } from './Whole'

const t = text.phone
/** Nearly every update takes less than a minute. After this long, something else may be wrong. */
const LONG = 3 * 60_000

/** Right after the code was scanned. */
export function Welcome() {
  return (
    <div className="phone-whole">
      <Whole mood="done" title={t.welcome.title} about={t.welcome.about} foot={<Button kind="main" onClick={() => set({ welcome: false })}>{t.welcome.start}</Button>}>
        <HomeScreen />
      </Whole>
    </div>
  )
}

/** This phone was never added, or it was removed. */
export const Unknown = ({ codeOld }: { codeOld: boolean }) => <LinkPc wrong={codeOld ? explain({ code: 'phone_code' }).text : t.link.unknown} />

/** Over everything while the PC doesn't answer. What was open stays as it was underneath. */
export function Away() {
  const [last] = useState(lastReached)
  return (
    <Dialog title={t.away.title} className="phone-whole" onClose={() => {}} locked>
      <Whole mood="search" title={t.away.title} about={t.away.about} foot={<Button kind="main" onClick={now}>{t.away.now}</Button>}>
        <p className="muted trying" role="status"><i className="busy" />{t.away.trying(last)}</p>
        <Checks />
      </Whole>
    </Dialog>
  )
}

/** Over everything while the PC puts in a new version: that it can't be reached is no trouble now. */
export function Updating() {
  const version = useApp((s) => (s.update.state === 'leaving' ? s.update.version : ''))
  const away = useApp((s) => s.away)
  const [long, setLong] = useState(false)
  useEffect(() => {
    const timer = setTimeout(() => setLong(true), LONG)
    return () => clearTimeout(timer)
  }, [])
  if (long && away) return <Away />
  return (
    <Dialog title={t.updates.title} className="phone-whole" onClose={() => {}} locked>
      <Whole mood="run" title={t.updates.title} about={t.updates.about(version)}>
        <p className="muted trying" role="status"><i className="busy" />{t.updates.back}</p>
      </Whole>
    </Dialog>
  )
}
