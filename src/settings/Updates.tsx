import { shell } from '../host'
import { attempt, saveSetting, useApp } from '../store'
import { explain, text } from '../text'
import type { Update } from '../types'
import { restart } from '../updates/restart'
import { Button, Switch } from '../ui/parts'
import { Row } from './SettingsPage'

const t = text.updates
const look = () => void attempt(shell('check_update'))

function how(update: Update | null, itself: boolean): string {
  switch (update?.state) {
    case 'looking': return t.checking
    case 'current': return t.current
    case 'fetching': return t.fetching(update.version, update.percent)
    case 'ready': return t.ready(update.version)
    case 'trouble': return explain(update.problem).text
    default: return itself ? t.idle : t.idleOff
  }
}

/** Which version this is, and whether new ones come by themselves. */
export function Updates() {
  const version = useApp((s) => s.version)
  const update = useApp((s) => s.update)
  const itself = useApp((s) => s.settings.updates ?? true)
  const restarting = useApp((s) => s.restarting)
  const under = update?.state === 'looking' || update?.state === 'fetching'
  const turn = (on: boolean) => void saveSetting({ updates: on }).then(() => on && look())
  return (
    <>
      <Row name={text.settings.version(version)} about={<span role="status">{how(update, itself)}</span>}>
        {update?.state === 'ready'
          ? <Button kind="main" disabled={restarting} onClick={() => void restart()}>{restarting ? t.restarting : t.restart}</Button>
          : <Button disabled={under} onClick={look}>{t.check}</Button>}
      </Row>
      <Row name={t.itself} about={t.itselfAbout}><Switch label={t.itself} on={itself} onChange={turn} /></Row>
    </>
  )
}
