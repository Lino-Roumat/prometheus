// The picture for the tour of 1.22.0: what is said before a project is deleted.

import { text } from '../text'
import { Button } from '../ui/parts'

const t = text.projects

export const Goes = () => (
  <div className="tour-window">
    <section className="tour-ask">
      <h2>{t.removeAsk}</h2>
      <p className="muted">{t.removeAbout({ name: text.tour.projects.sample, folder: 'boat', repo: null }, 4)}</p>
      <div className="actions"><Button>{text.cancel}</Button><Button kind="danger">{t.remove}</Button></div>
    </section>
  </div>
)
