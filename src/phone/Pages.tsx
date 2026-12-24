import { useState } from 'react'
import { set } from '../store'
import { explain, text } from '../text'
import { Button, Dialog } from '../ui/parts'
import { lastReached, now } from './door'
import { HomeScreen } from './HomeScreen'
import { Checks, LinkPc, Whole } from './Whole'

const t = text.phone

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
