// Pictures for the tour of 1.20.0: the files of a project, one that was changed, and an answer after a question.

import { Answered } from '../cards/QuestionCard'
import { FileCard, FileRow } from '../files/Files'
import { text } from '../text'
import type { FileInfo } from '../types'
import { Nano } from '../ui/Nano'
import { Asks } from './sample'

const t = text.tour.filing
const no = () => {}
const file = (name: string): FileInfo => ({ id: name, name, kind: 'text', size: 1 })

export const Listed = () => (
  <div className="tour-window about">
    <section><h2>{text.projects.files}</h2><ul>{t.files.map((name) => <li key={name}><FileRow file={file(name)} onOpen={no} /></li>)}</ul></section>
  </div>
)

export const Changed = () => (
  <>
    <Asks words={t.asked} />
    <FileCard icon="web" name={t.files[0]} about={text.files.lines(6, 0)} onOpen={no} onUndo={no} />
  </>
)

export const Continued = () => (
  <>
    <p className="tour-says">{t.before}</p>
    <Answered questions={[{ question: t.question, choices: t.choices.map((name) => ({ name })) }]} answers={[{ picked: [1] }]} />
    <div className="tour-says"><Nano mood="speak" size={52} /><p>{t.goesOn}</p></div>
  </>
)
