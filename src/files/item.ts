// A file of the person, as the thing it holds, so that it opens the way something a model made does.

import { kindOf } from '../panel/find'
import type { Item } from '../panel/items'
import type { FileInfo } from '../types'
import type { IconName } from '../ui/Icon'

const IN = 'file/'
const endOf = (name: string) => /\.([a-z0-9]+)$/i.exec(name)?.[1]?.toLowerCase() ?? ''

export function itemOf(file: Pick<FileInfo, 'id' | 'name'>, content: string): Item {
  const end = endOf(file.name)
  // what is done in one that runs is kept under this id, see core/src/store/creations.rs
  const id = IN + file.id
  return { id, kind: kindOf(end, content, true), name: file.name, named: true, language: end, versions: [{ ref: id, messageId: '', content, live: false, cut: false, at: 0 }], changing: false, missed: false }
}
export const isFile = (item: Item) => item.id.startsWith(IN)

const isPdf = (f: Pick<FileInfo, 'name'>) => endOf(f.name) === 'pdf'
/** What is read of it is the whole file, and not only the words in it. */
export const isWhole = (f: FileInfo) => f.kind === 'text' && !f.inside && !isPdf(f)
/** The same as in core/src/files. */
export const canChange = isWhole

/** What it is, for its icon and its name. */
export type What = 'picture' | 'zip' | 'pdf' | 'text' | ReturnType<typeof kindOf>
export function whatIs(f: FileInfo): What {
  if (f.kind === 'image') return 'picture'
  if (f.inside) return 'zip'
  if (isPdf(f)) return 'pdf'
  const end = endOf(f.name)
  return end === '' || end === 'txt' ? 'text' : kindOf(end, '', true)
}
const ICONS: Record<What, IconName> = { picture: 'image', zip: 'box', pdf: 'file', text: 'file', document: 'file', web: 'web', diagram: 'diagram', code: 'code' }
export const iconOf = (f: FileInfo): IconName => ICONS[whatIs(f)]

/** The files a page may load from beside it. */
export const partsOf = (file: FileInfo, content: string, all: FileInfo[]) =>
  whatIs(file) === 'web' ? all.filter((f) => f.id !== file.id && isWhole(f) && /\.(css|m?js)$/i.test(f.name) && content.toLowerCase().includes(f.name.toLowerCase())) : []
