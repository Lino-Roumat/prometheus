// The lists in the side panel.

import { useState, type ReactNode } from 'react'
import { text } from '../text'

/** More than this and what comes below would be hard to find. */
const FEW = 6

export function Row({ icon, name, about, hint, onClick }: { icon?: ReactNode; name: string; about?: string; hint?: string; onClick: () => void }) {
  return (
    <button type="button" className="panel-row" title={hint ?? name} onClick={onClick}>
      {icon}
      <span><b>{name}</b>{about && <small>{about}</small>}</span>
    </button>
  )
}

export function Group({ title, rows, every }: { title: string; rows: ReactNode[]; every?: boolean }) {
  const [all, setAll] = useState(false)
  if (!rows.length) return null
  const shown = all || every || rows.length <= FEW + 1 ? rows : rows.slice(0, FEW)
  return (
    <section aria-label={title}>
      <h3>{title}</h3>
      {shown}
      {shown.length < rows.length && <button type="button" className="quiet" onClick={() => setAll(true)}>{text.panel.showAll(rows.length)}</button>}
    </section>
  )
}
