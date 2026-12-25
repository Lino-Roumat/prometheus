import { useState } from 'react'
import { call } from '../host'
import { usePanel } from '../panel/state'
import { projectOf } from '../projects/state'
import { field, value } from '../steps/field'
import { attempt, useApp } from '../store'
import { text } from '../text'
import type { FileInfo, Message, Step } from '../types'
import { Icon, type IconName } from '../ui/Icon'
import { Button } from '../ui/parts'
import { iconOf, whatIs } from './item'
import { changesFile, fileIn, opensFile } from './steps'
import '../panel/panel.css'
import './files.css'

const t = text.files
const sum = (steps: Step[], name: string) => steps.reduce((all, s) => all + Number(value(s, name) ?? 0), 0)

/** A file in the list of its project. */
export const FileRow = ({ file, onOpen }: { file: FileInfo; onOpen: () => void }) => (
  <button type="button" className="open-file" aria-label={t.open(file.name)} onClick={onOpen}>
    <Icon name={iconOf(file)} /><span>{file.name}</span>{file.inside && <small>{text.inside(file.inside)}</small>}
  </button>
)

interface Look {
  icon: IconName
  name: string
  about: string
  /** It is what the panel shows. */
  on?: boolean
  gone?: boolean
  sent?: boolean
  onOpen: () => void
  onUndo: (() => void) | null
}

export const FileCard = ({ icon, name, about, on = false, gone = false, sent = false, onOpen, onUndo }: Look) => (
  <div className="file-card">
    <button type="button" className="card" disabled={gone} aria-pressed={on} onClick={onOpen}>
      <Icon name={icon} /><span><b>{name}</b><small>{about}</small></span>
    </button>
    {onUndo && <Button disabled={sent} onClick={onUndo}>{t.undo}</Button>}
  </div>
)

/** One file with everything the answer did with it. `file` is null once the project no longer has it. */
function One({ file, steps, live }: { file: FileInfo | null; steps: Step[]; live: boolean }) {
  const { on, at, show } = usePanel()
  const [sent, setSent] = useState(false)
  const changes = steps.filter(changesFile)
  const undone = changes.length > 0 && changes.every((s) => value(s, 'undone') === true)
  const back = changes.find((s) => value(s, 'back'))
  const about = !file ? t.gone : undone ? t.undone : changes.length ? t.lines(sum(changes, 'added'), sum(changes, 'removed')) : t.kinds[whatIs(file)]
  const undo = async () => {
    setSent(true)
    await attempt(call('undo_step', { id: back!.id }))
    setSent(false)
  }
  return (
    <FileCard
      icon={file ? iconOf(file) : 'file'} name={file?.name ?? field(steps[0]!, 'name') ?? ''} about={about}
      on={on && at.is === 'file' && at.id === file?.id} gone={!file} sent={sent}
      onOpen={() => show({ is: 'file', id: file!.id, own: true })} onUndo={back && file && !live ? () => void undo() : null}
    />
  )
}

/** The files of the project that an answer showed or changed. They open beside the chat. */
export function Files({ m, live }: { m: Message; live: boolean }) {
  const project = useApp((s) => projectOf(s, s.open?.chat.projectId))
  const steps = m.steps.filter(opensFile)
  const ids = [...new Set(steps.map(fileIn))]
  return ids.map((id) => <One key={id} file={project?.files.find((f) => f.id === id) ?? null} steps={steps.filter((s) => fileIn(s) === id)} live={live} />)
}
