// The three ways to add a file on a phone, for the + of the message box.

import { text } from '../text'
import type { IconName } from '../ui/Icon'

const t = text.phone.add

export const WAYS: { words: readonly string[]; icon: IconName; accept: string; camera: boolean }[] = [
  { words: t.camera, icon: 'camera', accept: 'image/*', camera: true },
  { words: t.pictures, icon: 'image', accept: 'image/*', camera: false },
  { words: t.file, icon: 'file', accept: '', camera: false },
]
