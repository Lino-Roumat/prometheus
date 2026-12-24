# How Prometheus is built

| Folder | What it is |
| --- | --- |
| `core/` | Rust. Everything that is not on screen: saved data, model apps, answers being written, daily copies. Knows nothing about windows. |
| `src-tauri/` | Rust. The Windows app around the core: the window, file dialogs, links, the password store. Thin on purpose. |
| `phone/` | Rust. The door through which the person's own phone reaches the core: who may come in, and the private road to it. |
| `fence/` | Rust, for Windows. Closes in the programs that the coding agent starts. Also the small helper program installed beside the app. |
| `src/` | React and TypeScript. Shows what the core says and sends back what the person does. |
| `libraries/` | Puts together the libraries that the apps a model makes may count on, so they work without internet. |
| `trial/` | Rust, never shipped. Pretend model apps, and a small web server so the tests drive the real screens on the real core. |
| `screens/` | Tests that use the app the way a person does. |

## Rules

- **The core owns the truth.** The screen keeps nothing that would be missed. An answer keeps being written when another chat is opened, and its words are saved as they come.
- **One door.** The screen only uses `call`, `shell` and `listen` from `src/host.ts`. `call` ends in `core/src/calls.rs`; `shell` is for what only the computer can do. Every new `shell` command is added in `src-tauri/src/main.rs` and in the pretend one, `trial/src/bin/bridge.rs`.
- **Problems are codes.** The core sends `Problem { code, app, detail }`; the words are in `src/text/problems.ts`.
- **All words on screen are in `src/text/`.** `scripts/check-words.mjs` finds the ones written elsewhere.
- **Right-click belongs to Windows in text boxes and on pictures**, because its menu corrects spelling, pastes and saves pictures. Everywhere else `src/ui/Popup.tsx` shows ours.
- **What an answer took is measured once**, in `core/src/chat/count.rs`, and saved with the answer. The speed counts only the time spent writing, as the model app says it or as the words came in. What was not measured is not shown.
- **A chat is a tree.** Editing a question or trying again adds a branch, so nothing is overwritten. `chats.head` is the last message of the version on screen.
- **Damaged data is never thrown away.** `core/src/backup.rs` goes back to the newest copy that works. When none does, the app opens on `src/Stuck.tsx`, and only the person can start fresh, which moves the old files aside.
- **Data upgrades only add.** Never change `core/src/store/schema.sql` once released; add a new file to `UPGRADES` in `store/mod.rs`.
- **What a model made lives in its answer.** The words of the answer are the only copy. `src/panel/find.ts` finds the files, documents, pages, apps and diagrams in them each time, and is the only idea of what counts as one; the same name again is a new version. The panel opens in any chat with a list of what is in it (`src/panel/contents.ts`), and the page of all creations finds them the same way in answers the core hands over in parts (`src/creations/state.ts`).
  - Saved apart is only what an answer can't hold: what the person did in a creation, and whether it is pinned or left out of the page (`core/src/store/creations.rs`). Its id is the answer with its first version and the place where it begins there, so `at` in `find.ts` must keep meaning the same. All versions share what was done.
  - An app that keeps something in `localStorage` tells the screen, which saves it (`core/src/preview.js`, `src/panel/creation.ts`). A page can say three things: what to keep, what went wrong, and what was blocked. The screen listens only to its own frame and believes only these shapes.
- **Libraries come with the app.** Models write the usual addresses of React, Three.js, Chart.js and others from habit, and a sealed page can't fetch them. `src/panel/libraries.ts` recognises the addresses and names; `libraries/build.mjs` makes the files, before the interface is built; `with_libraries` in `core/src/preview.rs` puts them in as the page is handed out, so the rules of the seal stay as they are. Three.js stays at 0.160, the last one that can still show pages written for older ones. Another library is a file in `libraries/parts/`, a line in `KNOWN`, and a page in `screens/made.ts`.
- **The words that tell a model how to make something** are in `core/src/chat/prompt.rs`. Try any change to them on a real small model as well, and on plain questions too: told how to write apps, it wrote one as an answer to "hi".
- **A project only adds to a question.** `core/src/chat/project.rs` puts its instructions and files in front of the conversation each time; nothing of it is copied into the chats. When the files are too long, the parts closest to the question are chosen and the answer says so.
- **A file is its words.** The screen takes them out (`src/chat/files.ts`, and `src/chat/zip.ts` for zips), because only it can read PDFs. The core keeps those words, or the picture, never the file itself.
  - A zip is one file with many inside (`core/src/store/zipped.rs`). Files that usually hold passwords are taken out before anything is saved, and what could not be read is named to the model and the person. Its limits count what really comes out of it, because a small zip can hold far too much.
  - Files stay with their question while everything fits. When it doesn't, they come with the last question instead (`core/src/chat/attached.rs`), and `parts.rs` chooses the parts closest to it. The answer says so.
- **Memory has one door in and one door out.** `core/src/chat/learn.rs` looks for something to remember after an answer, only with a local model and only in the person's own words, never in files or answers. `core/src/chat/lessons.rs` checks each line the model hands back, because small models invent. Try any change to these two on a real small model as well. `core/src/chat/recall.rs` is the only place that tells a model what is remembered, and it keeps it from cloud models unless the person allows that. Each change is a step under its answer that can be undone.
- **A long task never outgrows the model.** `core/src/chat/fit.rs` shortens what was found, then puts old rounds in one line each with the question (`journal.rs`), and learns from what the model app counts and refuses. `rounds.rs` keeps a model going that was cut off. Nothing here is written by a model, so nothing is invented.
- **A tool is one file.** It implements `Tool` from `core/src/tools/mod.rs`, is offered in `Toolbox::offered` there, and says how its steps look in `src/steps/kinds.tsx`. The core does the rest: `core/src/chat/rounds.rs` goes on until the model stops asking, `using.rs` runs the tools and saves each step, `fit.rs` shortens long results. A tool that fails tells the model why, and the answer goes on.
- **The coding agent keeps to its rules.** They were agreed with the person this app is made for, and only they can loosen them. In the project's folder it reads, changes and creates files and runs programs by itself, and deletes what it made. It asks before it downloads, deletes what was there before, or opens a file with passwords; every time for anything outside the folder, the internet and publishing. Never: administrator rights, Windows settings, Prometheus's own data. Each tool in `core/src/agent/` asks through `At::ask`; the cards are in `src/agent/AskCard.tsx`.
- **No change without a way back.** Every change goes through `Session::change`, which copies the project first (`core/src/agent/undo/`). What changed is worked out by looking at the whole folder again afterwards, so it also covers what programs did.
- **No program without the fence.** `core/src/agent/programs.rs` starts programs only through a `Runner`, which is the fence; without it models get no tool to run anything. The fence is two Windows accounts with few rights (one without internet), network filters, and a desktop nobody sees. Without internet a narrowed token can write only in the project and a private folder of its own. With internet the lowest level of trust does the same, because Windows refuses secure connections to a narrowed token; the project is marked for it only while the program runs. Before its first use in each start it tries to get out, and nothing runs if it can. `fence/trial/` tries every way out we know on a real Windows. Known to get out: names looked up through Windows (a program could spell a secret in them) and other programs on this PC that listen for connections. The ports of model apps are closed. A program can also read the other projects the agent was given, and with some effort change files that a program made there.
- **Only the person chooses the folder**, in a window of the app. The screen can't name one.
- **The web has one door.** Everything about searching is in `core/src/web/`, and the service behind it is one file there, so it can be exchanged. It must be free and never able to charge.
  - Pages are read by the service, never fetched by this PC. A model can be tricked by what it reads, so it only opens pages it found by searching or addresses the person wrote.
  - The titles and addresses of pages are kept, their text is not. A page has one number in the whole chat; `src/web/sources.ts` turns the numbers in an answer into links.
  - The words that tell a model when to search are measured. Try any change to them on a real small model as well.
- **GitHub has one door too**, `core/src/github/`. Reading is free. Whatever is sent there is asked first, every time, and what is sent is exactly what the person saw: it is worked out before the question (`bundle.rs`), and goes as one new version. Older versions that were saved in git on this PC stay there, because they may hold things nobody was shown.
  - The person signs in with a short code on GitHub (`sign_in.rs`). The app holds no secret of its own, only the public name of the GitHub App it signs in as, in `Site::default`. That GitHub App may read and write code, issues and pull requests, read test results, make and change repositories, and nothing else, and only in the repositories the person chose there. When it asks for more than before, the person has to accept that on GitHub, and until then `may` in `manage.rs` says so before anything is asked.
  - Git is built in (`folder.rs`), so nobody needs to install it. Programs of the agent can write in a project's `.git`, so its settings are not believed, and git reaches GitHub through our own web requests (`wire.rs`), which know one address. The key never comes near a project or a program.
  - A pull request is merged (`merge.rs`) only as the version the person saw: GitHub refuses when something was added since. The card shows its files, its tests and who made it.
  - Whole repositories (`manage.rs`, and the tools in `keeper.rs`) can be made, archived and shown or hidden, each time after a yes. Deleting is left out on purpose, although GitHub gives the same permission for it. Before one becomes public, the names of files in all of its versions are searched for passwords.
  - A project that is not on GitHub yet goes there with a repository of its own (`first.rs`). What would go is worked out in a git folder outside of the project, so looking changes nothing. Versions the person saved before stay on this PC, in the branch `before-github`.
  - An answer from GitHub can get lost. After a merge or a change that seems to have failed, GitHub is asked how things are now.
  - The other tools only reach the repository of their project. New files matching sensitive names are excluded. A change to a tracked sensitive path blocks the upload; taking such a file out is allowed, alone or with an example file and `.gitignore`, so that its words can't travel along under another name. This filename filter cannot recognize every credential.
  - After sending, the PC's own main version steps back to GitHub's when everything in it was sent. What stood there before stays under `refs/prometheus/saved`.
  - Whatever changes the folder goes through `Session::change`, so undo covers it. What was sent stays on GitHub.
  - The pretend GitHub, `trial/src/sim/github.rs` and `yard.rs`, uses real git repositories. The tests need git installed.
- **A model's web page is never trusted.** It only runs in the sealed preview, see `core/src/preview.rs`, and `phone/src/seal.rs` for a phone.
- **A phone shows the Prometheus on the PC.** Nothing is copied to it: the same screens talk to the same core, through `phone/src/door.rs` instead of the window. `src/phone/door.ts` is the third way behind `src/host.ts`.
  - It is off until the person turns it on. The door only listens on this PC itself. Tailscale brings the person's own devices to it (`tailscale.rs`, always `serve`, never `funnel`, which would be public), with encryption. Requests that came from the public internet or from another website are refused.
  - A phone is added with a code that works once, for five minutes, and ends after five wrong tries. It then has a key of its own in a cookie that pages can't read. The PC keeps only a mark of each key, in the password store. Removing a phone cuts it off at once.
  - What only the person at the PC can do is not in the door at all: choosing a folder, turning programs on, installing updates, adding a phone, opening folders, starting fresh. The phone shows these with a small sign, `OnPc`.
  - After a change on one screen the others hear `elsewhere` and read everything again. A phone that lost its connection does the same.
  - What is different on a phone hangs on `onPhone` in the code and `[data-on='phone']` in the styles, so the PC never changes with it. Theme and text size belong to each phone. The styles are in `src/phone/`.
  - `phone/src/screen/worker.js` keeps the empty screens on the phone, so it can say that the PC is off. It never keeps anything the person wrote.
  - A model's web page is sealed twice there (`seal.rs`): Chrome 152 and newer let it connect to nothing, and in any browser it can't make frames or calls. Known to get out in an older Chrome: the name of a website, when the page tries to leave. `screens/phone-seal.spec.ts` tries the ways out, `screens/frame-ways.ts` the ways to a frame.
  - The few words of Windows itself, such as the icon beside the clock, are in `src-tauri/src/phone.rs`.
- **Local means this PC.** Anything else is cloud, even another computer at home.
- **Another model app is one new file** in `core/src/models/`, plus a pretend one in `trial/src/sim/`.
- **No file over 400 lines.** The checks fail beyond that: split it.
- **Colours, sizes and shared parts** are in `src/ui/`. Use those before making new ones.

## Checks

```
npm run check                        # types, file sizes, and words outside src/text
npm test                             # small parts of the interface
cargo test -p prometheus-core -p prometheus-phone -p prometheus-trial
npm run screens                      # the real screens, with pretend models
```

## Publishing a release

1. Set the new version in `Cargo.toml`, `package.json` and `src-tauri/tauri.conf.json`, then run `npm install` and `cargo check` so both lock files follow.
2. Write what is new for the person using the app in `releases/v<version>.md`.
3. Merge to `main`, then open Actions, Release on GitHub and choose "Run workflow".

This starts `.github/workflows/release.yml`: it runs every check above, tries the installer on Windows as an update over the version published now, and publishes that same installer with its tag. Nothing is published when a check fails.

## Manual updates

The About section calls two desktop commands. The first keeps a stable release offer in Rust. The second accepts only the version that was offered. The model and the renderer cannot supply an installer path or URL. No background polling or GitHub connector token is involved.

The Windows job hashes the tested installer. The release job checks the downloaded artifact against that hash and records it in the job name `Publish v<version> SHA256 <digest>`. Keep this name and the x64 NSIS filename stable. Copies made before an update have a time in their name and are counted apart from the daily ones. The updater requires a successful Release run on main for the target commit, a matching publish job, a GitHub Actions release and asset, and matching SHA-256 values before and after the backup. The trust boundary is GitHub and this repository's release workflow. The installer remains unsigned. If the workflow record is unavailable, the in-app install stops.

For an upgrade test, install the previous release, keep a project, and run the Windows installer with the update flag as in `scripts/try-installer.ps1`. After the first release with this button, also test the complete Settings flow on a disposable Windows profile. Verify the backup has the project and that cancelling a prompt leaves the app running. 1.5.2 upgrades the data to schema 8, so an older version can't open it. To go back, close Prometheus, keep the data directory somewhere else, put the copy made before the update in its place as `prometheus.db`, and reinstall v1.5.1.
