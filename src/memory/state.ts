// Everything that is remembered, for the pages that show it.

import { useCallback, useEffect, useState } from 'react'
import { call } from '../host'
import { attempt, useApp } from '../store'
import type { Memory } from '../types'

/** null until it is read. It is read again when a chat adds something. */
export function useMemories(): [Memory[] | null, () => Promise<void>] {
  const [all, setAll] = useState<Memory[] | null>(null)
  const saved = useApp((s) => s.justSaved)
  const read = useCallback(async () => {
    const list = await attempt(call<Memory[]>('memories'))
    if (list) setAll(list)
  }, [])
  useEffect(() => void read(), [read, saved])
  return [all, read]
}
