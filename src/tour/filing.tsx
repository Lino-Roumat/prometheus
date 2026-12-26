// The pictures for the tour of 1.21.3: the files of a project, and where an online model starts.

import { FileRow } from '../files/Files'
import { text } from '../text'
import type { FileInfo } from '../types'

const file = (name: string): FileInfo => ({ id: name, name, kind: 'text', size: 1 })

export const Listed = () => (
  <div className="tour-window about">
    <section><h2>{text.projects.files}</h2><ul>{text.tour.files.names.map((name) => <li key={name}><FileRow file={file(name)} onOpen={() => {}} /></li>)}</ul></section>
  </div>
)

export const Online = () => (
  <div className="tour-window about">
    <section><h2>{text.place.cloud}</h2><p>{text.box.cloudStart}</p></section>
  </div>
)
