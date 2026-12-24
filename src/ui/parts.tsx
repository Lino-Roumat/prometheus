import { useEffect, useRef, useState, type ButtonHTMLAttributes, type ReactNode, type Ref, type SyntheticEvent } from 'react'
import { useBack } from '../phone/back'
import { onPhone } from '../phone/on'
import { text } from '../text'
import { Icon, type IconName } from './Icon'

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement>

export function Button({ kind = 'soft', ...p }: ButtonProps & { ref?: Ref<HTMLButtonElement>; kind?: 'soft' | 'main' | 'danger' }) {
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

/** Closes something that is open when the person clicks elsewhere or presses Escape. Otherwise that key is for others. */
export function useAway(open: boolean, onAway: () => void) {
  const ref = useRef<HTMLDivElement>(null)
  const away = useRef(onAway)
  away.current = onAway
  useEffect(() => {
    if (!open) return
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
  }, [open])
  return ref
}

/** A button that opens a small menu beside it, or at the bottom of a phone. The menu gets a function that closes it. */
export function Popover({ button, children, className = '', title = '' }: { title?: string; button: (p: { onClick: () => void; 'aria-expanded': boolean }) => ReactNode; children: (close: () => void) => ReactNode; className?: string }) {
  const [open, setOpen] = useState(false)
  const close = () => setOpen(false)
  const ref = useAway(open, close)
  return (
    <div className="popover" ref={ref}>
      {button({ onClick: () => setOpen(!open), 'aria-expanded': open })}
      {open && (onPhone
        ? <Sheet title={title} className={className} onClose={close}>{children(close)}</Sheet>
        : <div className={`menu ${className}`}>{children(close)}</div>)}
    </div>
  )
}

/** The browser keeps the keyboard inside, closes it on Escape and dims the rest. `typing` when writing is all it is for. */
export function Dialog({ title, onClose, children, className = '', locked = false, typing = false }: { locked?: boolean; typing?: boolean; title: string; onClose: () => void; children: ReactNode; className?: string }) {
  const ref = useRef<HTMLDialogElement>(null)
  useBack(!locked, onClose)
  useEffect(() => {
    // on a phone the first box would bring up the keyboard, over half of what there is to read
    if (onPhone && !typing) ref.current?.setAttribute('autofocus', '')
    ref.current?.showModal()
    if (onPhone && typing) ref.current?.querySelector<HTMLElement>('input, textarea')?.focus()
  }, [])
  // a dialog opened from inside this one also tells this one that it closes
  const own = (e: SyntheticEvent) => e.target === ref.current
  return (
    <dialog ref={ref} className={className} aria-label={title} onCancel={(e) => locked ? e.preventDefault() : own(e) && onClose()} onClose={(e) => own(e) && onClose()} onPointerDown={(e) => !locked && e.target === ref.current && onClose()}>
      <div className="dialog">{children}</div>
    </dialog>
  )
}

/** A menu on a phone: it comes up from the bottom, where the thumb is. */
export function Sheet({ title, about, onClose, children, className = '' }: { title: string; about?: string; onClose: () => void; children: ReactNode; className?: string }) {
  return (
    <Dialog title={title || text.phone.options} onClose={onClose} className={`sheet ${className}`}>
      {title && <header><div><h2>{title}</h2>{about && <small className="muted">{about}</small>}</div><IconButton icon="close" label={text.close} onClick={onClose} /></header>}
      <div className="sheet-body">{children}</div>
    </Dialog>
  )
}

/** Something only the person at the PC can do. */
export const OnPc = ({ children = text.phone.onlyOnPc }: { children?: ReactNode }) => <span className="on-pc"><Icon name="pc" />{children}</span>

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

export function FindBox({ label, value, onChange, typing = !onPhone }: { typing?: boolean; label: string; value: string; onChange: (v: string) => void }) {
  return (
    <label className="find">
      <Icon name="search" size={16} />
      <input type="text" autoFocus={typing} aria-label={label} placeholder={label} value={value} onChange={(e) => onChange(e.target.value)} />
    </label>
  )
}
