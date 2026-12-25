import { useEffect, useRef } from 'react'

/** A card that changed after a click stays in view, down to its buttons. When it first comes, the chat sees to that. */
export function useInView<T extends HTMLElement>(...changes: unknown[]) {
  const box = useRef<T>(null)
  const first = useRef(true)
  useEffect(() => {
    if (!first.current) box.current?.scrollIntoView({ block: 'nearest' })
    first.current = false
  }, changes)
  return box
}
