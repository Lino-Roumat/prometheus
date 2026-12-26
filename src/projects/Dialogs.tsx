import { useState } from 'react'
import { listed } from '../archive/listed'
import { openProject, useApp } from '../store'
import { text } from '../text'
import type { Chat, Project } from '../types'
import { Icon } from '../ui/Icon'
import { Ask, Button, Dialog } from '../ui/parts'
import { COLOURS, LookPicker, Picture, Tile, type Look } from './Picture'
import { byName, deleteProject, saveProject } from './state'

const t = text.projects

/** Says all that goes with a project before it does. */
export function DeleteProject({ project: p, onClose }: { project: Project; onClose: () => void }) {
  const chats = useApp((s) => s.chats.filter((c) => c.projectId === p.id).length)
  return <Ask title={t.removeAsk} about={t.removeAbout(p, chats)} yes={t.remove} onYes={() => void deleteProject(p.id)} onClose={onClose} />
}

/** Makes a project, or changes its name, the line under it and its picture. */
export function ProjectDialog({ old, onClose }: { old?: Project; onClose: () => void }) {
  const made = useApp((s) => s.projects.length)
  const [name, setName] = useState(old?.name ?? '')
  const [about, setAbout] = useState(old?.about ?? '')
  const [look, setLook] = useState<Look>(old ?? { icon: 'cube', colour: COLOURS[(made + 2) % COLOURS.length]! })
  const [saving, setSaving] = useState(false)
  const save = async () => {
    if (!name.trim() || saving) return
    setSaving(true)
    const p = await saveProject(old?.id ?? null, { name, about, icon: look.icon, colour: look.colour })
    setSaving(false)
    if (!p) return
    onClose()
    if (!old) openProject(p.id)
  }
  return (
    <Dialog title={old ? t.rename : t.new} onClose={onClose}>
      <form onSubmit={(e) => { e.preventDefault(); void save() }}>
        <h2>{old ? t.rename : t.new}</h2>
        <label className="field">{t.name}<input value={name} autoFocus maxLength={80} onChange={(e) => setName(e.target.value)} /></label>
        <label className="field">{t.about}<input value={about} placeholder={t.aboutHint} maxLength={160} onChange={(e) => setAbout(e.target.value)} /></label>
        <div className="look-field"><Tile {...look} large /><div><LookPicker look={look} onPick={(l) => setLook({ ...look, ...l })} /></div></div>
        <div className="actions">
          <Button onClick={onClose}>{text.cancel}</Button>
          <Button kind="main" type="submit" disabled={!name.trim() || saving}>{old ? text.save : t.create}</Button>
        </div>
      </form>
    </Dialog>
  )
}

export function InstructionsDialog({ project, onClose }: { project: Project; onClose: () => void }) {
  const [words, setWords] = useState(project.instructions)
  const save = async () => {
    if (await saveProject(project.id, { instructions: words })) onClose()
  }
  return (
    <Dialog title={t.instructions} onClose={onClose}>
      <h2>{t.instructions}</h2>
      <p className="muted">{t.noInstructions}</p>
      <div className="field"><textarea aria-label={t.instructions} autoFocus rows={10} value={words} onChange={(e) => setWords(e.target.value)} /></div>
      <div className="actions">
        <Button onClick={onClose}>{text.cancel}</Button>
        <Button kind="main" onClick={() => void save()}>{text.save}</Button>
      </div>
    </Dialog>
  )
}

export function MoveDialog({ chat, onMove, onClose }: { chat: Chat; onMove: (projectId: string) => void; onClose: () => void }) {
  const projects = useApp((s) => listed(s).projects)
  const row = (id: string, name: string, lead: React.ReactNode) => (
    <button key={id} type="button" className="item" aria-pressed={(chat.projectId ?? '') === id} onClick={() => { onClose(); onMove(id) }}>
      {lead}<span className="name">{name}</span>{(chat.projectId ?? '') === id && <Icon name="check" />}
    </button>
  )
  return (
    <Dialog title={t.moveTitle} onClose={onClose}>
      <h2>{t.moveTitle}</h2>
      <div className="move-list">
        {row('', t.noProject, <i />)}
        {[...projects].sort(byName).map((p) => row(p.id, p.name, <Picture icon={p.icon} colour={p.colour} />))}
      </div>
    </Dialog>
  )
}
