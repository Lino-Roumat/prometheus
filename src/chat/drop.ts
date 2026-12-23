import { useEffect, useEffectEvent, useState } from 'react'

/** Takes files dropped anywhere in the window, except on a part that takes them itself. True while some are held over it. */
export function useDrop(take: (files: FileList) => void): boolean {
  const [over, setOver] = useState(false)
  const taken = useEffectEvent(take)
  useEffect(() => {
    // words can be dragged too
    const mine = (e: DragEvent) => !!e.dataTransfer?.types.some((t) => t === 'Files') && !(e.target instanceof Element && e.target.closest('[data-takes-files]'))
    const move = (e: DragEvent) => setOver(mine(e))
    // without another element to go to, the mouse left the window
    const leave = (e: DragEvent) => !e.relatedTarget && setOver(false)
    const drop = (e: DragEvent) => {
      setOver(false)
      if (mine(e)) taken(e.dataTransfer!.files)
    }
    window.addEventListener('dragover', move)
    window.addEventListener('dragleave', leave)
    window.addEventListener('drop', drop)
    return () => {
      window.removeEventListener('dragover', move)
      window.removeEventListener('dragleave', leave)
      window.removeEventListener('drop', drop)
    }
  }, [])
  return over
}
