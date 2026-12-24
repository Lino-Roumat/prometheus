import { useState } from 'react'
import { titleOf } from '../panel/Card'
import { text } from '../text'
import type { Creation, useCreations } from './state'

/** Marks the creations of a list. When one is hidden, a note says so, with the way back. */
export function useHiding(mark: ReturnType<typeof useCreations>['mark']) {
  const [gone, setGone] = useState<Creation | null>(null)
  const markOf = (c: Creation) => (change: { pinned?: boolean; hidden?: boolean }) => {
    void mark(c.item.id, change)
    setGone(change.hidden ? c : null)
  }
  const note = gone && (
    <div className="gone" role="status">
      <span>{text.creations.hidden(titleOf(gone.item))}</span>
      <button type="button" onClick={() => { void mark(gone.item.id, { hidden: false }); setGone(null) }}>{text.creations.undo}</button>
    </div>
  )
  return { markOf, note }
}
