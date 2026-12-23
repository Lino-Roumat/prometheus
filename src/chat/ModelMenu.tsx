import { useEffect, useMemo, useRef, useState } from 'react'
import { allModels, choose, chosenModel, favourite, goTo, saveSetting, lookForModels, useApp } from '../store'
import { text } from '../text'
import type { Model } from '../types'
import { Icon } from '../ui/Icon'
import { Mark } from '../ui/Nano'
import { Button, Dialog, FindBox, IconButton, Popover } from '../ui/parts'

const t = text.models

/** Every model that can be picked. `onPick` closes the menu it is in. */
export function ModelList({ current, onPick }: { current?: string; onPick: (m: Model) => void }) {
  const sources = useApp((s) => s.sources)
  const favourites = useApp((s) => s.favourites)
  const [words, setWords] = useState('')
  const aliases = useApp(s => s.settings.aliases)
  const [editing, edit] = useState<Model | null>(null)
  const [at, setAt] = useState(-1)
  const list = useRef<HTMLDivElement>(null)
  useEffect(() => void lookForModels(), [])

  const groups = useMemo(() => {
    const all = allModels({ sources } as Parameters<typeof allModels>[0])
    const wanted = words.toLowerCase().split(' ').filter(Boolean)
    const match = all.filter((m) => wanted.every((w) => `${aliases?.[m.key] ?? ""} ${m.name} ${m.id} ${m.sourceName}`.toLowerCase().includes(w)))
    const loved = match.filter((m) => favourites.includes(m.key))
    const rest = match.filter((m) => !favourites.includes(m.key))
    const groups: [string, Model[]][] = [[t.favourites, loved], [t.local, rest.filter((m) => m.place === 'local')], [t.cloud, rest.filter((m) => m.place === 'cloud')]]
    return groups.filter(([, l]) => l.length)
  }, [sources, favourites, words, aliases])
  const flat = groups.flatMap(([, l]) => l)

  useEffect(() => {
    list.current?.querySelector('[data-at=true]')?.scrollIntoView({ block: 'nearest' })
  }, [at])

  if (sources && !sources.some((s) => s.models.length)) {
    return (
      <div className="empty">
        <b>{t.empty}</b>
        <p className="muted">{t.emptyAbout}</p>
        <Button onClick={() => goTo('settings')}>{t.openSettings}</Button>
      </div>
    )
  }
  const keys = (e: React.KeyboardEvent) => {
    if (editing) return
    if (e.key === 'ArrowDown') setAt(Math.min(at + 1, flat.length - 1))
    else if (e.key === 'ArrowUp') setAt(Math.max(at - 1, 0))
    else if (e.key === 'Enter' && e.target instanceof HTMLInputElement && flat[Math.max(at, 0)]) onPick(flat[Math.max(at, 0)]!)
    else return
    e.preventDefault()
  }
  return (
    <div onKeyDown={keys}>
      <FindBox label={t.find} value={words} onChange={(w) => { setWords(w); setAt(-1) }} />
      <div className="model-list" ref={list}>
        {!sources && <p className="muted">{t.looking}</p>}
        {sources && !flat.length && <p className="muted">{t.none}</p>}
        {groups.map(([name, models]) => (
          <section key={name} aria-label={name}>
            <h3>{name}</h3>
            {models.map((m) => {
              const loved = favourites.includes(m.key)
              return (
                <div key={m.key} className="model-row" data-at={flat[at] === m}>
                  <button type="button" className="item" aria-pressed={m.key === current} onClick={() => onPick(m)}>
                    <Mark place={m.place} />
                    <span className="name" title={m.name}>{aliases?.[m.key] || m.name}</span>
                    <small>{m.sourceName}</small>
                    {m.key === current ? <Icon name="check" /> : <i />}
                  </button>
                  <IconButton className="rename-model" icon="pen" size={15} label={'Rename ' + (aliases?.[m.key] || m.name)} onClick={() => edit(m)} />
                  <IconButton icon="star" size={15} filled={loved} data-on={loved} label={(loved ? t.unfavourite : t.favourite)(m.name)} onClick={() => void favourite(m.key, !loved)} />
                </div>
              )
            })}
          </section>
        ))}
      </div>
      {editing && <Dialog title="Rename model" onClose={() => edit(null)}>
        <form onSubmit={e => {
          e.preventDefault()
          const name = String(new FormData(e.currentTarget).get('alias') ?? '').trim()
          const next = { ...aliases }
          if (name && name !== editing.name) next[editing.key] = name
          else delete next[editing.key]
          void saveSetting({ aliases: next })
          edit(null)
        }}>
          <h2>Rename model</h2>
          <p className="muted">{editing.name} · {editing.sourceName}</p>
          <label className="field">Display name
            <input name="alias" autoFocus maxLength={60} placeholder={editing.name} defaultValue={aliases?.[editing.key] ?? ''} />
          </label>
          <small className="muted">Leave blank to restore the original name.</small>
          <div className="actions">
            <Button onClick={() => edit(null)}>{text.cancel}</Button>
            <Button type="submit" kind="main">{text.save}</Button>
          </div>
        </form>
      </Dialog>}
    </div>
  )
}

export function ModelMenu() {
  const model = useApp(chosenModel)
  const aliases = useApp(s => s.settings.aliases)
  const looking = useApp((s) => !s.sources)
  return (
    <Popover
      className="model-menu"
      button={(p) => (
        <button type="button" className="box-button" aria-label={text.box.model} {...p}>
          {model ? (
            <><Mark place={model.place} /><b>{aliases?.[model.key] || model.name}</b><span className="muted">{text.place[model.place]}</span></>
          ) : (
            <span className="muted">{looking ? t.looking : text.box.noModel}</span>
          )}
          <Icon name="down" size={16} />
        </button>
      )}
    >
      {(close) => <ModelList current={model?.key} onPick={(m) => { close(); void choose({ model: m.key }) }} />}
    </Popover>
  )
}
