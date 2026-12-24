// Pictures for the tour of 1.15.0: the page of a project, the tree in it, the split screen and the sidebar.

import { text } from '../text'
import type { Stand } from '../threads/order'
import { depthOf, StandNote } from '../threads/Threads'
import { Icon } from '../ui/Icon'
import { Pick } from '../ui/parts'

const t = text.tour.overview

type Line = [name: string, depth: number, stand: Stand | null]

/** The tree of conversations, as it stands on the page of a project. */
const Tree = ({ lines }: { lines: Line[] }) => (
  <section className="threads">
    <ul className="tree">
      {lines.map(([name, depth, stand]) => (
        <li key={name} style={depthOf(depth)}>
          <button type="button">{!depth && <Icon name="speech" size={16} />}<span>{name}</span>{stand ? <StandNote stand={stand} /> : <small>{text.projects.when(Date.now())}</small>}</button>
        </li>
      ))}
    </ul>
  </section>
)

const [one, two, three] = t.threads

export const Page = () => <Tree lines={[[text.threads.main, 0, null], [one, 1, 'done'], [two, 1, 'working'], [three, 1, 'waiting']]} />

export const Deeper = () => (
  <Tree lines={[[text.threads.main, 0, null], [one, 1, 'working'], [t.deep[0], 2, 'done'], [t.deep[1], 2, 'working'], [two, 1, 'asks']]} />
)

/** Two conversations next to each other, under the button that does it. */
export const SideBySide = () => (
  <div className="tour-window">
    <header><span /><span className="tour-here"><Icon name="beside" />{text.split.button}</span></header>
    <div className="tour-panes">
      {[[text.threads.main, t.said[0], t.said[1]], [one, t.said[2], t.said[3]]].map(([name, question, answer]) => (
        <div key={name}><b>{name}</b><div className="question"><div className="bubble">{question}</div></div><span>{answer}</span></div>
      ))}
    </div>
  </div>
)

/** The top of the sidebar, with its two sides. */
export const Aside = () => (
  <div className="tour-window">
    <header><Pick label={text.panel.which} value="project" options={[['project', text.panel.project], ['chat', text.panel.chat]]} onPick={() => {}} /><span className="tour-here"><Icon name="close" />{text.panel.close}</span></header>
    <div className="about">
      <section><h2>{text.projects.instructions}</h2><p className="muted">{t.instructions}</p></section>
      <section><h2>{text.projects.files}</h2><ul><li><Icon name="file" /><span>{t.file}</span></li></ul></section>
    </div>
  </div>
)
