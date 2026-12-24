// Pictures for the tour of 1.16.0: pointing at something in a creation, and a change that is quick.

import { text } from '../text'
import { Icon } from '../ui/Icon'
import { IconButton } from '../ui/parts'

const t = text.tour.changes
const label = text.panel.point

/** A creation with its button pointed at, and the box that asks what should change. */
export const Pointing = () => (
  <div className="tour-window">
    <header><b>{t.title}</b><span className="tour-here"><Icon name="point" />{label.open}</span></header>
    <div className="tour-made"><p>{t.story}</p><span>{t.button}</span></div>
    <div className="composer change-bar">
      <div className="chips"><span className="chip"><Icon name="point" size={16} /><span>{label.named(label.kinds.button, t.button)}</span></span></div>
      <div><span className="tour-typed">{t.ask}</span><IconButton className="send" icon="up" label={label.send} /></div>
    </div>
  </div>
)

/** The question and what came of it. */
export const Quick = () => (
  <>
    <div className="question"><div className="bubble">{t.ask}</div></div>
    <div className="card"><Icon name="web" /><span><b>{t.title}</b><small>{text.panel.versionOf(text.panel.kinds.app, 2, 2)}</small></span></div>
    <div className="tour-window tour-made after"><p>{t.story}</p><span>{t.button}</span></div>
  </>
)
