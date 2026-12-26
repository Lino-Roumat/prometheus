// The picture for the tour of 1.23.0: a thread that changed what another chat made.

import { FileCard } from '../files/Files'
import { text } from '../text'

const nothing = () => {}

export const Shared = () => (
  <div className="tour-window">
    <section><FileCard icon="web" name={text.tour.links.page} about={text.files.lines(4, 1)} onOpen={nothing} onUndo={nothing} /></section>
  </div>
)
