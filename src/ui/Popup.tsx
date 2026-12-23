import { useLayoutEffect, useRef, useState, type MouseEvent, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { notify } from '../store'

type Point = { x: number; y: number; owner: HTMLElement }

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
    document.addEventListener('scroll', down, true)
    window.addEventListener('resize', close)
    window.addEventListener('blur', close)
    return () => {
      document.removeEventListener('keydown', key, true)
      document.removeEventListener('pointerdown', down, true)
      document.removeEventListener('scroll', down, true)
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

export function usePopup() {
  const [point, setPoint] = useState<Point | null>(null)
  const open = (e: MouseEvent<HTMLElement>) => {
    e.preventDefault()
    e.stopPropagation()
    const owner = e.currentTarget
    const r = owner.getBoundingClientRect()
    setPoint(e.type === 'click' ? { owner, x: r.right - 192, y: r.bottom + 2 } : { owner, x: e.clientX, y: e.clientY })
  }
  const render = (items: ReactNode) => point && <Popup point={point} close={() => setPoint(null)}>{items}</Popup>
  return { open, render, shown: !!point }
}

export function TextMenu() {
  const [point, setPoint] = useState<Point | null>(null)
  useLayoutEffect(() => {
    const menu = (e: globalThis.MouseEvent) => {
      e.preventDefault()
      const owner = e.target
      if (!(owner instanceof HTMLElement)) return
      if (owner instanceof HTMLTextAreaElement || (owner instanceof HTMLInputElement && owner.selectionStart !== null) || window.getSelection()?.toString()) {
        setPoint({ owner, x: e.clientX, y: e.clientY })
      }
    }
    document.addEventListener('contextmenu', menu)
    return () => document.removeEventListener('contextmenu', menu)
  }, [])
  if (!point) return null
  const el = point.owner
  const field = el instanceof HTMLTextAreaElement || el instanceof HTMLInputElement ? el : null
  const secret = field?.type === 'password'
  const selected = field ? field.value.slice(field.selectionStart!, field.selectionEnd!) : window.getSelection()?.toString()
  const insert = (words: string) => {
    if (!field?.isConnected) return
    field.focus()
    document.execCommand(words ? 'insertText' : 'delete', false, words)
  }
  return <Popup point={point} close={() => setPoint(null)}>
    {selected && !secret && <button className="item" onClick={() => void navigator.clipboard.writeText(selected).catch(notify)}>Copy</button>}
    {field && !field.readOnly && <>
      {selected && !secret && <button className="item" onClick={() => document.execCommand('cut')}>Cut</button>}
      <button className="item" onClick={() => void navigator.clipboard.readText().then(s => s && insert(s)).catch(notify)}>Paste</button>
    </>}
    {field && <button className="item" onClick={() => field.select()}>Select all</button>}
  </Popup>
}
