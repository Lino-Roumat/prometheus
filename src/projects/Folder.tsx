import { useState } from 'react'
import { call, shell } from '../host'
import { onPhone } from '../phone/on'
import { attempt } from '../store'
import { text } from '../text'
import type { Project } from '../types'
import { Icon } from '../ui/Icon'
import { Button, IconButton, OnPc, Popover } from '../ui/parts'
import { ProgramOffer } from '../agent/Programs'
import { put } from './state'

const t = text.agent.folder

/** Where the coding agent works. Only the person can choose it, in a window of Windows itself. */
export function Folder({ project: p }: { project: Project }) {
  const [choosing, setChoosing] = useState(false)
  const choose = async () => {
    setChoosing(true)
    const now = await attempt(shell<Project | null>('choose_folder', { id: p.id }))
    if (now) put(now)
    setChoosing(false)
  }
  const forget = async () => {
    const now = await attempt(call<Project>('forget_folder', { id: p.id }))
    if (now) put(now)
  }
  return (
    <section aria-label={t.title}>
      <div className="aside-title">
        <h2>{t.title}</h2>
        {p.folder && !onPhone && (
          <Popover className="folder-menu below" button={(b) => <IconButton icon="more" label={t.more} {...b} />}>
            {(close) => (
              <>
                <button type="button" className="item" onClick={() => { close(); void attempt(shell('open_folder', { id: p.id })) }}><Icon name="projects" size={16} />{t.open}</button>
                <button type="button" className="item" onClick={() => { close(); void choose() }}><Icon name="pen" size={16} />{t.change}</button>
                <button type="button" className="item danger" onClick={() => { close(); void forget() }}><Icon name="close" size={16} />{t.forget}</button>
              </>
            )}
          </Popover>
        )}
      </div>
      {p.folder && <p className="folder-path">{p.folder}</p>}
      <p className="muted">{p.folder ? t.rules : t.about}</p>
      {p.folder && <ProgramOffer />}
      {onPhone && <OnPc>{p.folder ? text.phone.project.change : text.phone.project.folder}</OnPc>}
      {!p.folder && !onPhone && <Button disabled={choosing} onClick={() => void choose()}>{t.choose}</Button>}
    </section>
  )
}
