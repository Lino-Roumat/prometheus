import { useEffect, useState } from 'react'

/** Cards can follow each other in the same place, so a second click of a double click must not say yes to the next. */
export function useCalm() {
  const [calm, setCalm] = useState(false)
  useEffect(() => {
    const wait = setTimeout(() => setCalm(true), 400)
    return () => clearTimeout(wait)
  }, [])
  return calm
}
