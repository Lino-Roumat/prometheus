//! What a project adds to a question: its instructions and its files. When the files are longer than the
//! model's memory, the parts closest to the question are chosen, and the person is told.

use super::fit::{self, tokens, PICTURE};
use super::parts;
use crate::models::Model;
use crate::problem::Result;
use crate::store::{FilesLeft, Project, Store, StoredFile};
use crate::wire::{Picture, Turn};
use base64::{engine::general_purpose::STANDARD, Engine};

/// The files of a project, as far as a model can use them.
#[derive(Default)]
pub struct Files {
    texts: Vec<StoredFile>,
    /// All the words in them.
    whole: String,
    pictures: Vec<Picture>,
    /// Pictures it can't see.
    unseen: i64,
}

impl Files {
    pub fn read(store: &Store, p: &Project, model: &Model) -> Result<Files> {
        let mut out = Files::default();
        for f in &p.files {
            let mut file = store.file(&f.id)?;
            match file.data.take() {
                None => out.texts.push(file),
                Some(data) if model.vision => out.pictures.push(Picture { mime: file.mime, base64: STANDARD.encode(data) }),
                _ => out.unseen += 1,
            }
        }
        out.whole = parts::whole(&out.texts);
        Ok(out)
    }

    /// The room they take. They never get more than half, so that the conversation keeps some too.
    pub fn cost(&self, room: u64) -> u64 {
        let words = if self.whole.is_empty() { 0 } else { tokens(&self.whole) };
        (words + PICTURE * self.pictures.len() as u64).min(room / 2)
    }
}

/// `asked` is the words of the question, without what is attached to it.
pub fn add(turns: &mut [Turn], p: &Project, files: Files, memory: Option<u64>, asked: &str) -> FilesLeft {
    let system = &mut turns[0].text;
    system.push_str(&format!("\n\nThis chat is part of the person's project \"{}\".", p.name));
    if !p.about.is_empty() {
        system.push_str(&format!(" It is about: {}", p.about));
    }
    if !p.instructions.is_empty() {
        system.push_str(&format!("\n\nTheir instructions for every chat in it:\n{}", p.instructions));
    }
    let Files { texts, whole, mut pictures, unseen } = files;
    let mut left = FilesLeft { pictures: unseen, ..FilesLeft::default() };
    let last = turns.len() - 1;
    let mut room = memory.map(|m| {
        let all = fit::room(m);
        (all / 2).min(all.saturating_sub(fit::cost(&turns[0]) + fit::cost(&turns[last])))
    });
    if let Some(r) = &mut room {
        let fitting = pictures.len().min((*r / 2 / PICTURE) as usize);
        left.pictures += (pictures.len() - fitting) as i64;
        pictures.truncate(fitting);
        *r -= PICTURE * fitting as u64;
    }
    if whole.is_empty() || room.is_none_or(|r| tokens(&whole) <= r) {
        // always the same words at the start, so a local model does not read them again each time
        if !whole.is_empty() {
            turns[0].text.push_str(&format!("\n\nThe project's files:\n\n{}", whole.trim_end()));
        }
    } else {
        let (names, inside) = parts::named(&texts);
        let (chosen, partial) = parts::choose(&texts, asked, room.unwrap_or(0).saturating_sub(tokens(&inside)));
        left.partial = partial;
        turns[0].text.push_str(&format!("\n\nThe project's files are {names}. They are too long to read at once, so only parts of them come with the question. Say so when the answer may be in a part you were not given.{inside}"));
        turns[last].text.insert_str(0, &chosen);
    }
    turns[last].pictures.extend(pictures);
    left
}
