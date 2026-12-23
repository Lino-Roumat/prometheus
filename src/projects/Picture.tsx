import { Popover } from '../ui/parts'
import { text } from '../text'
import icons from './icons.json'

export type ProjectIcon = keyof typeof icons
export const ICONS = Object.keys(icons) as ProjectIcon[]
export const COLOURS = ['red', 'amber', 'green', 'blue', 'violet', 'grey'] as const
export type Colour = (typeof COLOURS)[number]

const t = text.projects

/** The pixel picture of a project, in its colour. */
export function Picture({ icon, colour, size = 18 }: { icon: string; colour?: string; size?: number }) {
  return (
    <svg className="project-icon" data-colour={colour} aria-hidden width={size} height={size} viewBox="0 0 9 9" shapeRendering="crispEdges">
      <path fill="currentColor" d={icons[icon as ProjectIcon] ?? icons.cube} />
    </svg>
  )
}

/** The same picture in white on a coloured square. */
export function Tile({ icon, colour, large }: { icon: string; colour: string; large?: boolean }) {
  return <span className={large ? 'tile large' : 'tile'} data-colour={colour}><Picture icon={icon} size={large ? 36 : 18} /></span>
}

export interface Look {
  icon: string
  colour: string
}

export function LookPicker({ look, onPick }: { look: Look; onPick: (l: Partial<Look>) => void }) {
  return (
    <>
      <div className="icon-grid" role="group" aria-label={t.icon}>
        {ICONS.map((i) => (
          <button key={i} type="button" aria-label={t.icons[i]} title={t.icons[i]} aria-pressed={look.icon === i} onClick={() => onPick({ icon: i })}><Picture icon={i} /></button>
        ))}
      </div>
      <div className="colour-row" role="group" aria-label={t.colour}>
        {COLOURS.map((c) => (
          <button key={c} type="button" data-colour={c} aria-label={t.colours[c]} title={t.colours[c]} aria-pressed={look.colour === c} onClick={() => onPick({ colour: c })} />
        ))}
      </div>
    </>
  )
}

/** The large square at the top of a project. It opens the choice of icon and colour. */
export function LookButton({ look, onPick }: { look: Look; onPick: (l: Partial<Look>) => void }) {
  return (
    <Popover
      title={t.changeLook} className="look-menu below"
      button={(p) => <button type="button" className="look-button" aria-label={t.changeLook} title={t.changeLook} {...p}><Tile {...look} large /></button>}
    >
      {() => <LookPicker look={look} onPick={onPick} />}
    </Popover>
  )
}
