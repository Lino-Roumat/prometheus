// Pictures for the tour of 1.18.0: a new version that is started from the phone, and one that was asked for in a chat.

import { text } from '../text'
import { Icon } from '../ui/Icon'
import { Button } from '../ui/parts'
import { VersionLine } from '../updates/VersionLine'
import { Asks } from './sample'

const t = text.tour.updating

export const FromThePhone = () => <div className="tour-window"><VersionLine version={t.version} /></div>

export const Asked = () => (
  <>
    <Asks words={t.asked} />
    <section className="sent did"><div><Icon name="save" /><div><b>{text.did.version(t.version)}</b></div><Button kind="main">{text.updates.restart}</Button></div></section>
  </>
)
