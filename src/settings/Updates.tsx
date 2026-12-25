import { call } from '../host'
import { onPhone } from '../phone/on'
import { attempt, saveSetting, useApp } from '../store'
import { explain, text } from '../text'
import type { Update } from '../types'
import { restart, useLeaving } from '../updates/restart'
import { Button, Switch } from '../ui/parts'
import { Row } from './SettingsPage'

const t = text.updates
const own = text.phone.updates
const look = () => void attempt(call('check_update'))

function how(update: Update, itself: boolean): string {
  switch (update.state) {
    case 'looking': return t.checking
    case 'current': return t.current
    case 'fetching': return t.fetching(update.version, update.percent)
    case 'ready': case 'leaving': return (onPhone ? own.ready : t.ready)(update.version)
    case 'trouble': return explain(update.problem).text
    default: return itself ? t.idle : t.idleOff
  }
}

/** Which version this is, and whether new ones come by themselves. A phone does the same for the PC. */
export function Updates() {
  const version = useApp((s) => s.version)
  const update = useApp((s) => s.update)
  const itself = useApp((s) => s.settings.updates ?? true)
  const leaving = useLeaving()
  const under = update.state === 'looking' || update.state === 'fetching'
  const turn = (on: boolean) => void saveSetting({ updates: on }).then(() => on && look())
  return (
    <>
      <Row name={text.settings.version(version)} about={<span role="status">{how(update, itself)}</span>}>
        {update.state === 'ready' || leaving
          ? <Button kind="main" disabled={leaving} onClick={() => void restart()}>{leaving ? t.restarting : onPhone ? own.now : t.restart}</Button>
          : <Button disabled={under} onClick={look}>{t.check}</Button>}
      </Row>
      <Row name={t.itself} about={t.itselfAbout}><Switch label={t.itself} on={itself} onChange={turn} /></Row>
    </>
  )
}
