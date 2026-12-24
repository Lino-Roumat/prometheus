import { useApp } from '../store'
import { text } from '../text'
import { Icon } from '../ui/Icon'
import { restart } from './restart'

const t = text.updates

/** Beside the buttons of the window, only while a new version is ready. */
export function UpdateButton() {
  const update = useApp((s) => s.update)
  const restarting = useApp((s) => s.restarting)
  if (update?.state !== 'ready') return null
  return (
    <button type="button" className="update-button" title={t.ready(update.version)} disabled={restarting} onClick={() => void restart()}>
      <Icon name="save" size={15} />{restarting ? t.restarting : t.restart}
    </button>
  )
}
