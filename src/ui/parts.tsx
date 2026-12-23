import { useEffect, useRef, useState, type ButtonHTMLAttributes, type ReactNode } from 'react'
import { text } from '../text'
import { Icon, type IconName } from './Icon'

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement>

export function Button({ kind = 'soft', ...p }: ButtonProps & { kind?: 'soft' | 'main' | 'danger' }) {
  return <button type="button" {...p} className={`button ${kind} ${p.className ?? ''}`} />
}

export function IconButton({ icon, label, size, filled, ...p }: ButtonProps & { icon: IconName; label: string; size?: number; filled?: boolean }) {
  return (
    <button type="button" aria-label={label} title={label} {...p} className={`icon-button ${p.className ?? ''}`}>
      <Icon name={icon} size={size} filled={filled} />
    </button>
  )
}

export function CopyButton({ value, label, words }: { value: string; label: string; words?: boolean }) {
  const [done, setDone] = useState(false)
  useEffect(() => {
    if (!done) return
    const t = setTimeout(() => setDone(false), 1500)
    return () => clearTimeout(t)
  }, [done])
  const copy = () => void navigator.clipboard.writeText(value).then(() => setDone(true))
  if (!words) return <IconButton icon={done ? 'check' : 'copy'} label={done ? text.copied : label} onClick={copy} />
  return (
    <button type="button" className="quiet" onClick={copy}>
      <Icon name={done ? 'check' : 'copy'} size={15} />
      {done ? text.copied : text.copy}
    </button>
  )
}

export function Pick<T extends string>({ label, value, options, onPick }: { label: string; value: T; options: [T, string][]; onPick: (v: T) => void }) {
  return (
    <div className="pick" role="group" aria-label={label}>
      {options.map(([v, name]) => (
        <button key={v} type="button" aria-pressed={v === value} onClick={() => onPick(v)}>{name}</button>
      ))}
    </div>
  )
}

export function Switch({ label, on, disabled, onChange }: { label: string; on: boolean; disabled?: boolean; onChange: (on: boolean) => void }) {
  return <button type="button" className="switch" role="switch" aria-checked={on} aria-label={label} disabled={disabled} onClick={() => onChange(!on)}><span /></button>
}

/** Closes something when the person clicks elsewhere or presses Escape. */
export function useAway(onAway: () => void) {
  const ref = useRef<HTMLDivElement>(null)
  const away = useRef(onAway)
  away.current = onAway
  useEffect(() => {
    const down = (e: PointerEvent) => {
      if (!ref.current?.contains(e.target as Node)) away.current()
    }
    const key = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || ref.current?.querySelector('dialog[open]')) return
      e.stopPropagation()
      away.current()
    }
    document.addEventListener('pointerdown', down, true)
    document.addEventListener('keydown', key, true)
    return () => {
      document.removeEventListener('pointerdown', down, true)
      document.removeEventListener('keydown', key, true)
    }
  }, [])
  return ref
}

/** A button that opens a small menu beside it. The menu gets a function that closes it. */
export function Popover({ button, children, className = '' }: { button: (p: { onClick: () => void; 'aria-expanded': boolean }) => ReactNode; children: (close: () => void) => ReactNode; className?: string }) {
  const [open, setOpen] = useState(false)
  const close = () => setOpen(false)
  const ref = useAway(close)
  return (
    <div className="popover" ref={ref}>
      {button({ onClick: () => setOpen(!open), 'aria-expanded': open })}
      {open && <div className={`menu ${className}`}>{children(close)}</div>}
    </div>
  )
}

/** The browser keeps the keyboard inside, closes it on Escape and dims the rest. */
export function Dialog({ title, onClose, children, className = '', locked = false }: { locked?: boolean; title: string; onClose: () => void; children: ReactNode; className?: string }) {
  const ref = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    ref.current?.showModal()
  }, [])
  return (
    <dialog ref={ref} className={className} aria-label={title} onCancel={(e) => locked ? e.preventDefault() : onClose()} onClose={onClose} onPointerDown={(e) => !locked && e.target === ref.current && onClose()}>
      <div className="dialog">{children}</div>
    </dialog>
  )
}

export function Ask({ title, about, yes, onYes, onClose }: { title: string; about: string; yes: string; onYes: () => void; onClose: () => void }) {
  return (
    <Dialog title={title} onClose={onClose}>
      <h2>{title}</h2>
      <p className="muted">{about}</p>
      <div className="actions">
        <Button onClick={onClose}>{text.cancel}</Button>
        <Button kind="danger" autoFocus onClick={() => { onClose(); onYes() }}>{yes}</Button>
      </div>
    </Dialog>
  )
}

export function FindBox({ label, value, onChange }: { label: string; value: string; onChange: (v: string) => void }) {
  return (
    <label className="find">
      <Icon name="search" size={16} />
      <input type="text" autoFocus aria-label={label} placeholder={label} value={value} onChange={(e) => onChange(e.target.value)} />
    </label>
  )
}
