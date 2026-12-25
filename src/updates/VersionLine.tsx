import { text } from '../text'
import { Icon } from '../ui/Icon'
import { Button } from '../ui/parts'
import { restart } from './restart'

const t = text.phone.updates

/** On the phone, where a chat starts: a new version waits on the PC, and one press puts it in there. */
export const VersionLine = ({ version }: { version: string }) => (
  <div className="line new-version" role="group" aria-label={text.updates.label}>
    <Icon name="save" />
    <span><b>{t.here(version)}</b><small>{t.hereAbout}</small></span>
    <Button kind="main" onClick={() => void restart()}>{t.now}</Button>
  </div>
)
