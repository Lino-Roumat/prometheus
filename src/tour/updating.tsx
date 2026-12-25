// The picture for the tour of 1.18.1: a new version that is started from the phone.

import { text } from '../text'
import { VersionLine } from '../updates/VersionLine'

export const FromThePhone = () => <div className="tour-window"><VersionLine version={text.tour.updating.version} /></div>
