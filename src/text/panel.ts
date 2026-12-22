const NAMES: Record<string, string> = {
  js: 'JavaScript', javascript: 'JavaScript', jsx: 'JavaScript', ts: 'TypeScript', typescript: 'TypeScript', tsx: 'TypeScript', py: 'Python', python: 'Python',
  rs: 'Rust', rust: 'Rust', cs: 'C#', csharp: 'C#', cpp: 'C++', 'c++': 'C++', c: 'C', go: 'Go', java: 'Java', kt: 'Kotlin', kotlin: 'Kotlin', php: 'PHP', rb: 'Ruby', ruby: 'Ruby',
  css: 'CSS', scss: 'CSS', json: 'JSON', yaml: 'YAML', yml: 'YAML', toml: 'TOML', xml: 'XML', sql: 'SQL', glsl: 'GLSL', lua: 'Lua', swift: 'Swift', vue: 'Vue',
}

export const panel = {
  label: 'Side panel',
  open: 'Open side panel',
  close: 'Close the panel',
  empty: 'Code, documents and web pages will open here',
  kinds: { web: 'Web page', code: 'Code', document: 'Document' },
  codeIn: (language: string) => (NAMES[language] ? `${NAMES[language]} code` : 'Code'),
  writing: (kind: string) => `${kind}, being written`,
  cut: (kind: string) => `${kind}, not finished`,
  versionOf: (kind: string, n: number, of: number) => `${kind}, version ${n} of ${of}`,
  versions: 'Versions',
  count: (n: number, of: number) => `${n} of ${of}`,
  older: 'Older version',
  newer: 'Newer version',
  isOlder: 'You are looking at an older version.',
  toLatest: 'Back to the latest',
  save: 'Save to your PC',
  saved: 'Saved',
  pageSoon: 'The page opens when it is written.',
  sealed: 'This page is sealed. It cannot reach your files, your chats or the internet.',
  wantsInternet: 'This page asks for something from the internet, which is blocked here, so parts of it may be missing.',
  cutAbout: 'The answer stopped before the end, so this may be incomplete.',
}
