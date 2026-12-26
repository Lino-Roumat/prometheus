// The words of the Projects pages.

const count = (n: number, one: string) => `${n} ${one}${n === 1 ? '' : 's'}`
const DAY = 86_400_000

/** "Today", "Friday", "2 weeks ago", or a date when it is long ago. */
export function when(time: number, now = Date.now()): string {
  const midnight = (t: number) => new Date(t).setHours(0, 0, 0, 0)
  // a day with a clock change is not exactly 24 hours long
  const days = Math.round((midnight(now) - midnight(time)) / DAY)
  if (days <= 0) return 'Today'
  if (days === 1) return 'Yesterday'
  if (days < 7) return new Date(time).toLocaleDateString('en', { weekday: 'long' })
  if (days < 14) return 'Last week'
  if (days < 31) return `${Math.floor(days / 7)} weeks ago`
  return new Date(time).toLocaleDateString('en', { day: 'numeric', month: 'long', year: 'numeric' })
}

export const projects = {
  title: 'Projects',
  pinned: 'Pinned projects',
  find: 'Find a project',
  none: 'No project has that name.',
  new: 'New project',
  newAbout: 'Give it a name and an icon. The rest can wait.',
  create: 'Create',
  name: 'Name',
  about: 'What it is about',
  aboutHint: 'One line, if you like',
  icon: 'Icon',
  colour: 'Colour',
  changeLook: 'Change the icon',
  has: (chats: number, files: number) => [count(chats, 'chat'), files && count(files, 'file')].filter(Boolean).join(', '),
  when,
  instructions: 'Instructions',
  editInstructions: 'Edit instructions',
  noInstructions: 'Tell the model what it should always know or do in this project.',
  files: 'Files',
  addFiles: 'Add files',
  noFiles: 'Add pictures, PDFs, text, code or zips that every chat here can use.',
  filesAbout: 'They go to the model you choose in each chat, so a cloud model receives them too.',
  removeFile: (name: string) => `Remove ${name}`,
  removeFileAsk: 'Remove this file?',
  removeFileAbout: (name: string) => `The project will no longer have “${name}”. The original on your PC is not touched.`,
  removeFileYes: 'Remove',
  reading: 'Reading the file',
  side: 'About this project',
  more: (name: string) => `Options for ${name}`,
  open: 'Open project',
  rename: 'Edit name',
  pin: 'Pin',
  unpin: 'Unpin',
  remove: 'Delete',
  removeAsk: 'Delete this project?',
  removeAbout: (p: { name: string; folder: string | null; repo: object | null }, chats: number) => [
    `“${p.name}” will be gone for good, with ${chats ? `${chats === 1 ? 'its chat' : `its ${chats} chats`}, everything made in ${chats === 1 ? 'it' : 'them'}, ` : ''}its files, its instructions and what was remembered about it.`,
    'It can remain in the daily copies and those made before an update.',
    p.folder && (p.repo ? 'The folder on your PC and the repository on GitHub stay as they are.' : 'The folder on your PC stays as it is.'),
  ].filter(Boolean).join(' '),
  move: 'Move to a project',
  moveTitle: 'Move this chat',
  noProject: 'No project',
  left: (l: { partial: number; attached?: number; pictures: number }) => [
    l.attached && 'What you added is longer than the model’s memory, so only the parts closest to your question were read.',
    l.partial && `The project’s files are longer than the model’s memory, so only the parts closest to your question were read.`,
    l.pictures && `${count(l.pictures, 'picture')} in the project could not be shown to this model.`,
  ].filter(Boolean).join(' '),
  icons: {
    cube: 'Block', code: 'Code', speech: 'Speech', case: 'Briefcase', star: 'Star', heart: 'Heart', leaf: 'Leaf', music: 'Music',
    rocket: 'Rocket', pad: 'Game', chart: 'Chart', camera: 'Camera', bulb: 'Idea', cup: 'Cup', flask: 'Science', globe: 'World',
  },
  colours: { red: 'Red', amber: 'Amber', green: 'Green', blue: 'Blue', violet: 'Violet', grey: 'Grey' },
}
