import { useApp } from '../store'
import { text } from '../text'
import { Icon } from '../ui/Icon'
import { restart, useLeaving } from './restart'

const t = text.updates

/** Beside the buttons of the window, only while a new version is ready. */
export function UpdateButton() {
  const update = useApp((s) => s.update)
  const leaving = useLeaving()
  if (update.state !== 'ready' && update.state !== 'leaving') return null
  return (
    <button type="button" className="update-button" title={t.ready(update.version)} disabled={leaving} onClick={() => void restart()}>
      <Icon name="save" size={15} />{leaving ? t.restarting : t.restart}
    </button>
  )
}
