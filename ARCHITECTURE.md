# How Prometheus is built

| Folder | What it is |
| --- | --- |
| `core/` | Rust. Everything that is not on screen: saved data, model apps, answers being written, daily copies. Knows nothing about windows. |
| `src-tauri/` | Rust. The Windows app around the core: the window, file dialogs, links, the password store. Thin on purpose. |
| `phone/` | Rust. The door through which the person's own phone reaches the core, and who may come in. |
| `line/` | Rust. The private line between the phone and the PC, both ends of it. |
| `android/` | The phone app: a little Kotlin around a web view and the phone's end of the line. |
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
  - An app that keeps something in `localStorage` tells the screen, which saves it (`core/src/preview.js`, `src/panel/creation.ts`). A page can say four things: what to keep, what went wrong, what was blocked, and what the person pointed at. The screen listens only to its own frame and believes only these shapes.
  - **A change is only the lines that change.** The model writes them between marks, and `src/panel/edits.ts` puts them in. All changes of one answer go in together once it is done, or none of them. When it isn't clear where one belongs, nothing is guessed: what is there stays, and the person can ask for all of it again. The new version is worked out each time and saved nowhere, so a change needs the answers before it. The one exception is a change made from another chat, see "What was made in a project belongs to all of it". That is why `makers` hands them over too when a branch changed something from before it (`copied`).
  - **Pointing** (`core/src/point.js`, `src/panel/ChangeBar.tsx`) names a part of a creation. While it is on, the page gets no clicks. What was pointed at goes to the model at the end of the question, in a `part` block with its name and its lines (`src/panel/pointed.ts`). The question is the only copy of it, and the chat shows it as a small label. The words at its end, "Change nothing else.", are measured: without them a small model changed every button that looked the same.
- **Libraries come with the app.** Models write the usual addresses of React, Three.js, Chart.js and others from habit, and a sealed page can't fetch them. `src/panel/libraries.ts` recognises the addresses and names; `libraries/build.mjs` makes the files, before the interface is built; `with_libraries` in `core/src/preview.rs` puts them in as the page is handed out, so the rules of the seal stay as they are. Three.js stays at 0.160, the last one that can still show pages written for older ones. Another library is a file in `libraries/parts/`, a line in `KNOWN`, and a page in `screens/made.ts`.
- **The words that tell a model how to make something** are in `core/src/chat/prompt.rs`. Try any change to them on a real small model as well, and on plain questions too: told how to write apps, it wrote one as an answer to "hi". How to write a change is there as well (`CHANGES`) and has to match `edits.ts`. It is only told once there is something to change, or "hi" was answered with a change.
- **A project only adds to a question.** `core/src/chat/project.rs` puts its instructions and files in front of the conversation each time; nothing of it is copied into the chats. When the files are too long, the parts closest to the question are chosen and the answer says so.
- **Every chat of a project is a thread, and one of them is its main chat.** A chat is never two things: `chats.main` marks the one, and a thread that was given a job is an ordinary chat the person can open and write in. A project opens on its own page (`src/projects/ProjectPage.tsx`), never in a chat: there are all its conversations, what was made in them, and what the models know about it.
- **A project goes with everything in it.** `delete_project` in `core/src/threads/bring.rs` stops the answers in its chats, then deletes the chats, files, facts and the project in one step, or nothing when a part fails. `Agent::deleted` drops what lies outside of the saved data: zips, and the copies for Undo that no answer has any more. The folder on the PC and the repository on GitHub are never touched. Whatever new thing is kept for a project has to go there too.
- **Sharing work out needs a yes, every time.** `core/src/threads/give.rs` is a tool like any other: it asks with a list, and nothing begins before the person said yes. Every chat of a project has it, down to threads three levels below the main chat (`DEEPEST` in `threads/mod.rs`). With its job a thread also gets what the person last said and attached, because small models leave half of it out of the job.
- **Results climb one level at a time.** `jobs` holds who gave what to whom, and `Chat.parent` is the first who did, which makes the tree on the screen (`src/threads/order.ts`). When the last thread a chat started ends, `bring.rs` asks that chat to put the results together, once, by itself. Until it has done so its last answer isn't its last word (`Chat.waits`), and whoever gave it its own job goes on waiting. "Stop all" stops everything below a chat, and then nothing happens until the person goes on. What a deleted thread had given out goes to the chat above it.
- **The person goes first.** Model apps on this PC answer one at a time (`core/src/chat/gate.rs`), so what the person asks passes the threads that wait. Two chats never change one folder at the same time: the second one waits (`Session::change`).
- **What a model on this PC wrote stays here.** A thread can hold what the person only told a local model. So a cloud model is not told of a chat that a local model wrote in, and gets no result from it (`stays_here` in `core/src/threads/mod.rs`).
- **A branch is a copy.** "Branch from here" copies the chat up to that answer into a new one, so both go on by themselves. `messages.copy_of` marks the copies, and the page of creations leaves them out. Versions within one chat, from editing or trying again, are something else, see "A chat is a tree".
- **The words about threads** are in `core/src/threads/told.rs` and `give.rs`. Try any change to them on a real small model as well, and on plain questions too.
- **A file is its words.** The screen takes them out (`src/chat/files.ts`, and `src/chat/zip.ts` for zips), because only it can read PDFs. The core keeps those words, or the picture, never the file itself.
  - A zip is one file with many inside (`core/src/store/zipped.rs`). Files that usually hold passwords are taken out before anything is saved, and what could not be read is named to the model and the person. Its limits count what really comes out of it, because a small zip can hold far too much.
  - Files stay with their question while everything fits. When it doesn't, they come with the last question instead (`core/src/chat/attached.rs`), and `parts.rs` chooses the parts closest to it. The answer says so.
- **A link is a copy.** The + links a creation or a conversation to a question, from any project or none (`src/links/`, `core/src/links.rs`). Its words as they are at that moment become a file of the question, with a row in `links` that says where they came from, so all rules for files hold. Changed in the answer, a linked creation becomes one of its own. In the project it was made in, the model is told to use the tool instead, which changes it for everybody. A link the person makes may go to a cloud model, and the box says so when a local model wrote it.
- **A project's file can be seen and changed in a chat.** `core/src/files/` is three tools, offered in every chat of a project with files or creations, its threads too. `show_project_file` puts a file in front of the person, `add_to_project_file` and `change_project_file` change the copy in the project and save it, at once and with Undo. Only files that are their own words can be changed: no pictures, PDFs or zips.
  - The words before each change are kept in `file_versions`, one version for each answer and the last fifty of a file. A change that comes while another answer wrote the same file is refused, never mixed in.
  - On the screen a file is turned into the same `Item` as something a model made (`src/files/item.ts`), so both open in the same view (`src/panel/ItemView.tsx`), run in the same seal, and can be pointed at. Its id there is `file/<id>`, and what the person did in a page of theirs is kept under it (`file_kept`).
  - **What was made in a project belongs to all of it.** For a model, creations of the project's other conversations are files too, by the same three tools (`made.rs`). Only a screen can find them, so the core asks one (`Event::Creations`); without a screen there are none. A change is a new version of the same creation, kept as a file with a row in `links`, one for each answer (`core/src/store/links.rs`). `findItems` puts these versions between those of the answers, in every chat that has the creation, and `Event::Versions` says when there are new ones. The chat it was made in is told with its next question that its own words are old. What a model on this PC wrote or changed is not named to a cloud model.
  - How a change is asked for is measured on a real small model. Asked to add an act to a roadmap, one put it in the place of the act before, however the words of that tool said not to. A tool of its own for adding stopped that.
- **Memory has one door in and one door out.** `core/src/chat/learn.rs` looks for something to remember after an answer, only with a local model and only in the person's own words, never in files or answers. `core/src/chat/lessons.rs` checks each line the model hands back, because small models invent. Try any change to these two on a real small model as well. `core/src/chat/recall.rs` is the only place that tells a model what is remembered, and it keeps it from cloud models unless the person allows that. Each change is a step under its answer that can be undone.
- **A long task never outgrows the model.** `core/src/chat/fit.rs` shortens what was found, then puts old rounds in one line each with the question (`journal.rs`), and learns from what the model app counts and refuses. `rounds.rs` keeps a model going that was cut off. Nothing here is written by a model, so nothing is invented.
- **Max is many answers instead of one** (`core/src/chat/max/`). A model on this PC answers the question 8 times without knowing its other answers, compares them, improves the best one, and looks for mistakes until it finds none. That is up to 40 passes, and each is a step of its own.
  - A model sees mistakes where there are none, and repairing those makes a good answer worse. So a change is only taken when it wins twice against the answer before it, each time in another order (`judge.rs`).
  - Answers whose last line says the same result are right or wrong together, so votes for them are counted together. On a small model that chose a right answer for one more question of seven than before.
  - Whether a page works can't be seen from reading it. A screen opens each one where nobody sees it, presses its buttons and keys, and says what went wrong (`open.rs`, `src/panel/tryOut.ts`, `core/src/tryout.js`). A page that works goes before one that doesn't.
  - Only the first answer is written with all tools. The others get what it found, and may only calculate, so nothing is sent or changed eight times. What a tool does to the world is its `Deed` in `core/src/tools/mod.rs`. Changes to a project's files, in its folder or in Prometheus, are made once and then looked over (`work.rs`).
  - `calculate` runs a little JavaScript in a closed place without files, programs or internet. It is there because small models get numbers and dates wrong in their head, and check their answers badly without it. Its days have no time zones, so none of them moves. Small JavaScript programs in an answer are run the same way (`max/ran.rs`), because a model guesses what its own program prints.
  - What it writes on the way stands among its thoughts, and the best answer so far is kept in `Draft::best`. That is the answer when the person presses Stop, or when something breaks.
  - Not for models online: one answer would use up the free requests of a day. There `max` means the highest effort the service has.
  - The words for the model are in `words.rs`, and measured. Try any change to them on a real small model as well.
- **A tool is one file.** It implements `Tool` from `core/src/tools/mod.rs`, is offered in `Toolbox::offered` there, and says how its steps look in `src/steps/kinds.tsx`. The core does the rest: `core/src/chat/rounds.rs` goes on until the model stops asking, `using.rs` runs the tools and saves each step, `fit.rs` shortens long results. A tool that fails tells the model why, and the answer goes on.
- **What the person can do here, a model can do for them.** `core/src/inside/` is four tools for Prometheus itself: look, add, change, remove. They are offered only when the person wrote the question, never to a thread that works on a job, so nothing a model reads or passes on can move things around.
  - What can be taken back is done at once, and its step says how: `back.rs` does nothing where the person has gone on since. Archiving and deleting always show a list first, in which the person can leave some out. Words of the person never go to a service online without a question.
  - Remembering is left to `learn.rs` where that works. Asked to save facts itself, a small model also saved that the printer was broken.
  - With little memory they are left out where a model works in a folder (`make_room` in `core/src/chat/fit.rs`), because what they cost is missing for the work.
  - What only the person at the PC can do (signing in, choosing a folder, programs, phones) gets a button that leads there. A new version is got for them (`newest.rs`), and the button that restarts into it stands under the answer: a restart would cut off the very answer that began it.
  - A cloud model doesn't hear of conversations a local model wrote in, and not of memory unless the switch is on. The same rules as everywhere, so they are asked in the same places.
  - Something new that the person can do in the app belongs in here too: a setting is one line in `settings.rs`, anything else a field in `change.rs` or a word in `add.rs`. The words for the model are measured, on plain questions too.
- **Questions and quizzes are cards** (`core/src/cards/`, `src/cards/`). The model hands over the whole card at once, and the core notes each click in its step, in order. So the question after the last answer is the one on every screen, and a click that comes twice changes nothing.
  - `ask_person` ends its answer, and what the person chose stays below it. The model goes on in a new answer (`Next::Anew`, `Job::anew` in `core/src/chat/job.rs`): between the two stands a question the screen doesn't show, `ANSWERS`, that hands the choices to the model. So whatever looks for the last thing the person asked has to look through it.
  - When Prometheus closes while a card waits, the card stays, and once all is answered the chat goes on by itself. Pressing Stop ends the questions.
  - `give_quiz` waits for nobody and is the last word of its answer (`Next::Over`), so no words come in later and push the card away or give away what is right. The model hears how it went with the next question.
  - A thread that works on a job doesn't ask, because everything else would wait. It hears what the person answered in the chat that gave it the job.
  - When to ask is in `HINT` in `ask.rs`, and it is measured: only before larger work, never on "hi" or a plain question. Try any change on a real small model as well.
- **Archived is out of sight, not gone.** Conversations and projects have a mark of their own, creations use the one that leaves them out of their page. Everything that lists things asks for those without it. The Archive page shows the rest, and brings it back or deletes it.
- **The coding agent keeps to its rules.** They were agreed with the person this app is made for, and only they can loosen them. In the project's folder it reads, changes and creates files and runs programs by itself, and deletes what it made. It asks before it downloads, deletes what was there before, or opens a file with passwords; every time for anything outside the folder, the internet and publishing. Never: administrator rights, Windows settings, Prometheus's own data. Each tool in `core/src/agent/` asks through `At::ask`; the cards are in `src/agent/AskCard.tsx`.
- **No change without a way back.** Every change goes through `Session::change`, which copies the project first (`core/src/agent/undo/`). What changed is worked out by looking at the whole folder again afterwards, so it also covers what programs did.
- **No program without the fence.** `core/src/agent/programs.rs` starts programs only through a `Runner`, which is the fence; without it models get no tool to run anything. The fence is two Windows accounts with few rights (one without internet), network filters, and a desktop nobody sees. Without internet a narrowed token can write only in the project and a private folder of its own. With internet the lowest level of trust does the same, because Windows refuses secure connections to a narrowed token; the project is marked for it only while the program runs. Before its first use in each start it tries to get out, and nothing runs if it can. `fence/trial/` tries every way out we know on a real Windows. Known to get out: names looked up through Windows (a program could spell a secret in them) and other programs on this PC that listen for connections. The ports of model apps are closed. A program can also read the other projects the agent was given, and with some effort change files that a program made there. Windows has no simple lock for these, tried in 1.17.0: names are looked up by a service that doesn't pass on who asked, a filter on the listening side isn't told who connects from the same PC, and taking back the rights to a big project takes too long to do before each start.
- **A program with a window is still in the fence.** `Seen` in `runner.rs` says whether one is to be seen. Then it makes its window on the person's own desktop, at the lowest level of trust and with only the rights that takes (`fence/src/windows/shown.rs`), so it can't type in other windows, hear the keys meant for them, see the screen or read the clipboard. Known to be left: it can read the titles of windows, and the words in text boxes of old kinds of programs. That is one reason why nothing opens by itself.
- **Play opens what the agent made.** The model only says how it is started (`show.rs`); nothing runs before the person presses Play, and that press is the yes. `apps.rs` starts it and keeps an eye on it until it is closed, by the person or with Prometheus. What it said last is kept, so "Ask to repair it" can hand it on.
  - A page gets a window of the app (`src-tauri/src/play.rs`) with nothing of Prometheus in it: commands are taken only from the main window, its files come through an address of its own that hands out nothing but the project, and what it saves lies in a folder for each project. It reaches the internet only when the step says so.
  - Playing is for the PC. A phone shows what is open and can close it.
- **A zip goes into a project with everything in it.** Chats only keep the words of a zip, so for a project the zip itself is kept beside the data (`zips.rs`) until its chat or file is gone. `unpack.rs` refuses names that lead out of the folder, and leaves out links and `.git`. It is a change like any other, with a way back.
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
- **Up to three chats share the screen** (`src/split/`). `State.split` holds them in their order and is empty for one alone. `State.open` is the one in use, which the title, the list of chats and the sidebar on the right follow. A part of the screen that belongs to one of them stands inside `Beside`, and `useApp` then shows it that chat as the open one, so nothing in `src/chat/` needs to know about the others. What the core says goes to each chat that is on the screen (`seen` in `src/store.ts`).
- **There is one sidebar on the right**, `src/panel/`. For a chat of a project it has two lists: what belongs to the project, and what is in this chat. The person opens and closes it for every chat at once (`aside` in the settings). Where it would cover the chat it only opens when it is asked for there, and that isn't remembered.
- **A model's web page is never trusted.** It only runs in the sealed preview, see `core/src/preview.rs`, and `phone/src/seal.rs` for a phone.
- **A phone shows the Prometheus on the PC.** Nothing is copied to it: the same screens talk to the same core, through `phone/src/door.rs` instead of the window. `src/phone/door.ts` is the third way behind `src/host.ts`.
  - It is off until the person turns it on. Then the PC listens on the line (`line/`, built on [iroh](https://www.iroh.computer)). Each end has a secret key, and its public half is its name, so both have proven who they are, and everything is encrypted between them. They talk directly when their networks allow it, otherwise through a meeting point that can't read along. iroh's makers run those for free and without any promise, for "development and hobby use": for many users Prometheus would need its own.
  - The picture in Settings holds where the PC is and a code that lets one phone in. The code works once, for ten minutes, and ends after five wrong tries. The phone then has a key in a cookie that pages can't read, which only works together with its name on the line. The PC keeps only a mark of both, in the password store. Removing a phone cuts it off at once, and strangers don't even get to see the empty screens.
  - Phones that were added in 1.6.0 come through Tailscale (`tailscale.rs`, always `serve`, never `funnel`, which would be public). That only runs while there are any. No new ones can be added that way, and it can go once nobody uses it.
  - What only the person at the PC can do is not in the door at all: choosing a folder, turning programs on, adding a phone, opening folders, starting fresh. The phone shows these with a small sign, `OnPc`.
  - After a change on one screen the others hear `elsewhere` and read everything again. A phone that lost its connection does the same.
  - What is different on a phone hangs on `onPhone` in the code and `[data-on='phone']` in the styles, so the PC never changes with it. Theme and text size belong to each phone, see `src/phone/own.ts`. The styles are in `src/phone/`.
  - `phone/src/screen/worker.js` keeps the empty screens on the phone, so it can say that the PC is off. It never keeps anything the person wrote.
  - A model's web page is sealed twice there (`seal.rs`): Chrome 152 and newer let it connect to nothing, and in any browser it can't make frames or calls. Known to get out in an older Chrome: the name of a website, when the page tries to leave. `screens/phone-seal.spec.ts` tries the ways out, `screens/frame-ways.ts` the ways to a frame.
  - The few words of Windows itself, such as the icon beside the clock, are in `src-tauri/src/phone.rs`.
- **The phone app is only a frame.** Its web view shows the screens of the PC, so a new version of Prometheus rarely needs a new app. What the screens may ask of it is in `src/phone/app.ts` and `Screen.kt`: scan, open a link, save a file, and little more. A screen must also work with an older app, so add to this and don't change it.
  - The web view asks an address on the phone itself, and the line passes that on to the PC. It can reach nothing else (`Seal.kt`), which is one more wall around the pages of models.
  - The one page that the app brings along is `src/phone/start.tsx`, for when there is no PC to show. The words that Android itself shows are in `android/app/src/main/res/values/words.xml`.
- **Local means this PC.** Anything else is cloud, even another computer at home.
- **Another model app is one new file** in `core/src/models/`, plus a pretend one in `trial/src/sim/`.
- **No file over 400 lines.** The checks fail beyond that: split it.
- **Colours, sizes and shared parts** are in `src/ui/`. Use those before making new ones.

## Checks

```
npm run check                        # types, file sizes, and words outside src/text
npm test                             # small parts of the interface
cargo test -p prometheus-core -p prometheus-line -p prometheus-phone -p prometheus-trial
npm run screens                      # the real screens, with pretend models
```

A release stops when one test fails, and GitHub's computers are slow now and then. So a test never counts on something being quick:

- It waits until it is so (`wait_for` and `until` in `trial/tests/common`), and not for a fixed time.
- When it checks what goes on right now, it first waits for that very thing, not for what comes before it.
- What a screen test looks for stays there for more than a second. Playwright looks only once a second in the end.

## The phone app

```
npm run build:app                    # its page and the line, needs the Android tools at ANDROID_HOME
cd android && ./gradlew assembleDebug
scripts/try-app.sh <APK> <APK>       # on a pretend phone, as GitHub does, see screens/app.ts
```

Android only installs an update that is signed with the same key as the version before. The key is a secret of the repository, `ANDROID_KEY`: a PKCS 12 file in base64, with `prometheus` as its name and password. It is used for releases only: elsewhere the app is signed with a key for trying, so it can't be published or installed over the real one. Keep a copy somewhere safe. When the key is lost, everybody has to remove the app and link the phone again.

The PC's code points to `Prometheus.apk` of the newest release, so keep that name.

## Publishing a release

1. Set the new version in `Cargo.toml`, `package.json` and `src-tauri/tauri.conf.json`, then run `npm install` and `cargo check` so both lock files follow.
2. Write what is new for the person using the app in `releases/v<version>.md`.
3. Make the tour of this version, see below. The checks fail without one.
4. Merge to `main`, then open Actions, Release on GitHub and choose "Run workflow".

This starts `.github/workflows/release.yml`: it runs every check above, tries the installer on Windows as an update over the version published now, tries the phone app on a pretend phone, and publishes those same two files with their tag. Nothing is published when a check fails.

## The tour of a version

Every version comes with a little tour that shows what is new inside the app, also a small one that only repairs things: then one stop says what works better. It begins by itself at the first start after an update, and can be taken again in Settings, About. To add one:

1. Put its words in `src/text/tour.ts`: for each stop a title and a sentence or two, about what the person can do now.
2. Add the version at the top of `src/tour/tours.ts`, with one to five stops, the most important first. Each stop needs one of these:
   - `at` points at a part of the app that everybody has. Give that part `data-tour="name"`, and name the page it is on in `go`.
   - `picture` is for what isn't there for everybody, such as an answer or a card that asks. Make it from the app's own parts with sample words, as in `src/tour/agent.tsx`, so it always looks like the real thing. It can't be clicked.
3. Take the oldest tour away when there are more than three, with its words and pictures.
4. Look at every stop in light, in dark, in a small window and on a phone.

`src/tour/tours.test.ts` checks that this version has a tour and that it is short. `screens/tour.spec.ts` walks through all of them, so it fails when a part that a stop points at was removed or renamed.

`toured` in the settings is the newest version whose tour was shown. Whoever skipped versions sees the tour of each one, the newest first. Someone who has only just installed Prometheus sees none. On a phone it never begins by itself.

## Updates

Prometheus updates the way Discord does. The core (`core/src/update/`) looks for a new version soon after the start and every few hours, and gets it in the background. Then a button beside those of the window restarts into it. Whoever never presses it gets the new version at the next start. The switch in About turns that off: then it looks only when asked, and nothing goes in without the button.

1. **What is published** (`github.rs`). It must be a stable release and a file made by GitHub Actions, and the successful Release run on main for that commit must have a job named `Publish v<version> SHA256 <digest>` with the same SHA-256. The Windows job hashes the installer it tested, and the release job checks the file against that. Keep this name and the name of the x64 installer. The trust boundary is GitHub and this repository's release workflow. The installer itself is unsigned.
2. **What waits on the PC** (`shelf.rs`). The installer and a note of what it must be lie in `updates/ready` in the app's local folder. The file is checked once more right before it starts.
3. **Going in** (`going.rs`). The button does the same on the PC, on a phone and under an answer: it asks for `install_update`. Every screen hears `leaving`, and the one on the PC notes what is open in it. Then nothing more is saved (`Calls` in `src-tauri/src/updates.rs`), and the saved data is copied, always. Copies made before an update have a time in their name and are counted apart from the daily ones. Then the installer starts with `/P /UPDATE /R`: it shows only how far it is, keeps everything, and opens the app again. A note says which version was tried, so the next one that opens can tell how it went. At a start each version is tried only once, so an update that can't go in never keeps the app from opening.
4. **Coming back** (`src/updates/restart.ts`). After the button, the chat that was open and words that were not sent yet are there again. Then the tour begins. A phone waits meanwhile, and reads its screens again when a new version answers. What was open and typed there is kept until then, and gone when the app is closed.

The installer never suggests to uninstall. `src-tauri/installer.nsh` makes it go straight through over any older version, also when it was downloaded and opened by hand, or started by a Prometheus from before 1.12.0. It hooks into the template of the Tauri bundler, so look there again when Tauri gets a new version.

`scripts/try-installer.ps1` tries all of that on a real Windows: over the version that is published, at a start, with the button, and asked for the way a phone does.

An older version can't open data that a newer one upgraded. To go back, close Prometheus, keep the data folder somewhere else, put the copy made before the update in its place as `prometheus.db`, and install the older version. Turn "Update by itself" off, or it updates again.

## Comparing coding agents

The [local comparison guide](scripts/agent-bench.md) covers four repeatable maintenance tasks. Keep the model and permissions fixed. The scorer compares the resulting files and records elapsed time. The scripted regression tests in `trial/tests/tools.rs` and `trial/tests/agent.rs` separately measure tool execution and file handling with simulated providers.
