import { useLayoutEffect, useRef, useState, type MouseEvent, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { shell } from '../host'
import { onPhone } from '../phone/on'
import { attempt, notify } from '../store'
import { text } from '../text'
import { Sheet } from './parts'

type Point = { x: number; y: number; owner: HTMLElement; link?: string }

// The browser's top layer keeps the menu above later rows and outside scrolling containers.
function Popup({ point, close, children }: { point: Point; close: () => void; children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const node = ref.current!
    node.showPopover()
    node.style.left = Math.max(6, Math.min(point.x, innerWidth - node.offsetWidth - 6)) + 'px'
    node.style.top = Math.max(6, Math.min(point.y, innerHeight - node.offsetHeight - 6)) + 'px'
    const down = (e: Event) => {
      if (!node.contains(e.target as Node)) close()
    }
    // an answer that is being written elsewhere scrolls too, and has nothing to do with this menu
    const scrolled = (e: Event) => {
      if ((e.target as Node).contains(point.owner)) close()
    }
    const key = (e: KeyboardEvent) => {
      if (e.key === 'Escape' || e.key === 'Tab') {
        close()
        if (e.key === 'Escape') {
          e.preventDefault()
          e.stopPropagation()
          point.owner.focus({ preventScroll: true })
        }
      }
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault()
        e.stopPropagation()
        const buttons = Array.from(node.querySelectorAll<HTMLButtonElement>('button:enabled'))
        const at = buttons.findIndex(b => b === document.activeElement)
        buttons[(at + (e.key === 'ArrowDown' ? 1 : at < 0 ? 0 : -1) + buttons.length) % buttons.length]?.focus()
      }
    }
    document.addEventListener('keydown', key, true)
    document.addEventListener('pointerdown', down, true)
    document.addEventListener('scroll', scrolled, true)
    window.addEventListener('resize', close)
    window.addEventListener('blur', close)
    return () => {
      document.removeEventListener('keydown', key, true)
      document.removeEventListener('pointerdown', down, true)
      document.removeEventListener('scroll', scrolled, true)
      window.removeEventListener('resize', close)
      window.removeEventListener('blur', close)
    }
  }, [point])
  return createPortal(
    <div popover="manual" ref={ref} className="menu popup" onMouseDown={e => e.preventDefault()}
      onClick={e => { e.stopPropagation(); close() }}>{children}</div>,
    point.owner.closest('dialog') ?? document.body,
  )
}

/** Windows' own menu is better here: it corrects spelling, pastes without asking, and saves pictures.
 *  A phone selects words where it is held, so there everything to read is left to it. */
const leftToWindows = (at: Element) => !!at.closest(onPhone ? 'textarea, input, img, .messages, .panel' : 'textarea, input, img')
const linkAt = (at: Element) => at.closest('a')?.getAttribute('href') ?? undefined
const selected = () => window.getSelection()?.toString() ?? ''
const copy = (words: string) => void navigator.clipboard.writeText(words).catch(notify)

function LinkItems({ url }: { url: string }) {
  return <>
    <button className="item" onClick={() => void attempt(shell('open_link', { url }))}>{text.openLink}</button>
    <button className="item" onClick={() => copy(url)}>{text.copyLink}</button>
  </>
}

/** The menu of one thing on the screen. On a link inside it, what can be done with the link comes first. */
export function usePopup() {
  const [point, setPoint] = useState<Point | null>(null)
  const open = (e: MouseEvent<HTMLElement>) => {
    const at = e.target as Element
    if (e.type !== 'click' && leftToWindows(at)) return
    e.preventDefault()
    e.stopPropagation()
    const owner = e.currentTarget
    const r = owner.getBoundingClientRect()
    setPoint(e.type === 'click' ? { owner, x: r.right - 192, y: r.bottom + 2 } : { owner, x: e.clientX, y: e.clientY, link: linkAt(at) })
  }
  const close = () => setPoint(null)
  const render = (items: ReactNode, title = '', about?: string) => point && (onPhone
    ? <Sheet title={title} about={about} onClose={close}><div onClick={close}>{items}</div></Sheet>
    : <Popup point={point} close={close}>{point.link && <LinkItems url={point.link} />}{items}</Popup>)
  return { open, render, shown: !!point }
}

/** Everywhere else: links and selected words. The rest of the browser's menu, such as Reload, has no place in an app. */
export function TextMenu() {
  const [point, setPoint] = useState<Point | null>(null)
  useLayoutEffect(() => {
    // the menu of a phone's browser knows how to share and to look up words
    if (onPhone) return
    const menu = (e: globalThis.MouseEvent) => {
      const at = e.target
      if (at instanceof Element && leftToWindows(at)) return
      e.preventDefault()
      if (!(at instanceof HTMLElement)) return
      const link = linkAt(at)
      if (link || selected()) setPoint({ owner: at, x: e.clientX, y: e.clientY, link })
    }
    document.addEventListener('contextmenu', menu)
    return () => document.removeEventListener('contextmenu', menu)
  }, [])
  if (!point) return null
  const words = selected()
  return <Popup point={point} close={() => setPoint(null)}>
    {point.link && <LinkItems url={point.link} />}
    {words && <button className="item" onClick={() => copy(words)}>{text.copy}</button>}
  </Popup>
}
