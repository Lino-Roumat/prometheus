//! Puts what is in a zip into the project's folder. A zip can come from anywhere, so nothing in it decides where
//! it goes: names that lead out are refused, links and git's own files are left out.

use super::look::{spec, word};
use super::place::{Folder, Place};
use super::session::{Session, State};
use crate::tools::{At, Deed, Outcome, Tool, ToolSpec};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::PathBuf;
use std::sync::Arc;
use zip::ZipArchive;

/// What comes out counts, not what the zip says about itself.
const LARGEST: u64 = 4 * 1024 * 1024 * 1024;
const MANY: usize = 100_000;
/// How many names a model is told.
const NAMED: usize = 40;

type Open = ZipArchive<io::BufReader<File>>;

/// What goes where.
struct Plan {
    files: Vec<(usize, Place)>,
    /// The one folder that everything in the zip was in, when it is left out.
    own: Option<String>,
    left: Vec<String>,
    git: bool,
}

/// What computers add by themselves.
fn litter(name: &str) -> bool {
    let last = name.rsplit('/').next().unwrap_or("");
    name.starts_with("__MACOSX/") || name.contains("/__MACOSX/") || [".DS_Store", "Thumbs.db", "desktop.ini"].contains(&last)
}

fn few(names: &[String]) -> String {
    let more = names.len().saturating_sub(NAMED);
    format!("{}{}", names[..names.len() - more].join(", "), if more > 0 { format!(" and {more} more") } else { String::new() })
}

fn open(at: &PathBuf) -> Result<Open, String> {
    let file = File::open(at).map_err(|e| e.to_string())?;
    ZipArchive::new(io::BufReader::new(file)).map_err(|e| format!("The zip can't be opened: {e}."))
}

fn plan(zip: &mut Open, folder: &Folder, to: &Place) -> Result<Plan, String> {
    if zip.len() > MANY {
        return Err("There are too many files in this zip.".into());
    }
    let mut p = Plan { files: vec![], own: None, left: vec![], git: false };
    let mut names = vec![];
    for n in 0..zip.len() {
        let entry = zip.by_index_raw(n).map_err(|e| format!("The zip is damaged: {e}."))?;
        // some programs write folders the way Windows does
        let name = entry.name().replace('\\', "/");
        if entry.is_dir() || name.ends_with('/') || litter(&name) {
            continue;
        }
        let parts: Vec<&str> = name.split('/').collect();
        if name.starts_with('/') || name.contains(':') || parts.contains(&"..") {
            return Err(format!("Nothing was unpacked: {name} in this zip wants to be outside its folder. Tell the person that this zip is not to be trusted."));
        }
        if parts.iter().any(|p| p.eq_ignore_ascii_case(".git")) {
            p.git = true;
        } else if entry.is_symlink() || entry.encrypted() {
            p.left.push(name);
        } else {
            names.push((n, name));
        }
    }
    // A folder that was made into a zip is not wanted again inside the empty folder of the project, and a newer
    // version of what is there belongs in the same place.
    let first = names.first().and_then(|(_, n)| Some(n.split_once('/')?.0.to_string()));
    let empty = fs::read_dir(&to.path).map_or(true, |all| all.flatten().all(|e| e.file_name() == ".git"));
    let known = |own: &str| names.iter().filter(|(_, n)| to.path.join(&n[own.len() + 1..]).exists()).count() * 2 >= names.len();
    p.own = first.filter(|f| names.iter().all(|(_, n)| n.split_once('/').is_some_and(|(a, _)| a == f)) && (empty || known(f)));
    for (n, name) in names {
        let short = p.own.as_ref().map_or(name.as_str(), |own| &name[own.len() + 1..]);
        match folder.find(&if to.name == "." { short.to_string() } else { format!("{}/{short}", to.name) }) {
            Ok(place) if place.inside => p.files.push((n, place)),
            _ => p.left.push(name),
        }
    }
    if p.files.is_empty() { Err("There is nothing in this zip that can be unpacked.".into()) } else { Ok(p) }
}

/// Returns the names of what could not be read.
fn unpack(zip: &mut Open, plan: &Plan, state: &mut State) -> Result<Vec<String>, String> {
    let mut room = LARGEST;
    let mut bad = vec![];
    for (n, place) in &plan.files {
        let failed = |e: io::Error| format!("{} could not be written: {e}. What was unpacked before it is there. Tell the person that Undo takes it back.", place.name);
        let Ok(entry) = zip.by_index(*n) else {
            bad.push(place.name.clone());
            continue;
        };
        let new = !place.path.exists();
        if let Some(parent) = place.path.parent() {
            fs::create_dir_all(parent).map_err(failed)?;
        }
        let mut file = File::create(&place.path).map_err(failed)?;
        if new {
            state.made.insert(place.name.clone());
        }
        match io::copy(&mut entry.take(room + 1), &mut file) {
            Ok(size) if size <= room => room -= size,
            Ok(_) => {
                drop(file);
                let _ = fs::remove_file(&place.path);
                return Err("This zip holds more than 4 GB, so it was not unpacked to its end. Tell the person that Undo takes back what is there.".into());
            }
            Err(_) => {
                drop(file);
                let _ = fs::remove_file(&place.path);
                bad.push(place.name.clone());
            }
        }
    }
    Ok(bad)
}

pub struct Unpack {
    pub session: Arc<Session>,
    /// The zips of this chat and its project, by name.
    pub zips: Vec<(String, PathBuf)>,
}

impl Unpack {
    fn which(&self, asked: &str) -> Result<(String, PathBuf), String> {
        let low = asked.to_lowercase();
        let found = self.zips.iter().find(|(n, _)| n.to_lowercase() == low || n.to_lowercase() == format!("{low}.zip"));
        let only = || (asked.is_empty() && self.zips.len() == 1).then(|| &self.zips[0]);
        let names: Vec<String> = self.zips.iter().map(|(n, _)| n.clone()).collect();
        found.or_else(only).cloned().ok_or_else(|| format!("There is no such zip. The person gave you: {}.", few(&names)))
    }
}

#[async_trait]
impl Tool for Unpack {
    fn deed(&self) -> Deed {
        Deed::Made
    }
    fn spec(&self) -> ToolSpec {
        let names: Vec<String> = self.zips.iter().map(|(n, _)| n.clone()).collect();
        let about = format!("Unpacks a zip the person gave you into the project's folder, with everything in it, also pictures. Before that, nothing of it is in the folder. There is: {}.", few(&names));
        let inputs = json!({
            "zip": { "type": "string", "description": "The name of the zip" },
            "folder": { "type": "string", "description": "Where to put it, from the project's folder. Leave it out for the project's folder itself." },
            "replace": { "type": "boolean", "description": "True to replace files that are there already" },
        });
        spec("unpack_zip", &about, inputs, &["zip"])
    }
    fn starting(&self, i: &Value) -> Value {
        json!({ "zip": word(i, "zip") })
    }
    async fn run(&self, i: Value, at: &At<'_>) -> Outcome {
        let shown = self.starting(&i);
        let (name, path) = match self.which(word(&i, "zip")) {
            Ok(z) => z,
            Err(e) => return Outcome::failed(e, shown),
        };
        let to = match self.session.folder.find(word(&i, "folder")) {
            Ok(p) if p.inside && !p.path.is_file() && !p.name.split('/').any(|n| n.eq_ignore_ascii_case(".git")) => p,
            Ok(p) => return Outcome::failed(format!("{} is not a folder of the project.", p.name), shown),
            Err(e) => return Outcome::failed(e, shown),
        };
        let shown = json!({ "zip": name, "folder": if to.name == "." { Value::Null } else { json!(to.name) } });
        let replace = i["replace"] == true || i["replace"] == "true";
        let me = self.session.clone();
        let looked = tokio::task::spawn_blocking(move || {
            let mut zip = open(&path)?;
            let plan = plan(&mut zip, &me.folder, &to)?;
            let there: Vec<String> = plan.files.iter().filter(|(_, p)| p.path.exists()).map(|(_, p)| p.name.clone()).collect();
            if !there.is_empty() && !replace {
                return Err(format!("Nothing was unpacked, because these are there already: {}. Unpack it into another folder, or set replace to true if the person wants them replaced.", few(&there)));
            }
            Ok((zip, plan))
        });
        let (mut zip, plan) = match looked.await.unwrap_or_else(|e| Err(e.to_string())) {
            Ok(all) => all,
            Err(e) => return Outcome::failed(e, shown),
        };
        let after = shown.clone();
        self.session.change(&shown, at, move |_, state| {
            let bad = unpack(&mut zip, &plan, state)?;
            let names: Vec<String> = plan.files.iter().map(|(_, p)| p.name.clone()).filter(|n| !bad.contains(n)).collect();
            let mut said = format!("Unpacked {} files: {}.", names.len(), few(&names));
            if let Some(own) = &plan.own {
                said.push_str(&format!(" There is no folder {own}: everything in the zip was in it, so it was left out."));
            }
            if plan.git {
                said.push_str(" Its .git folder was left out, because git's own files are never taken from a zip.");
            }
            let left = [plan.left, bad].concat();
            if !left.is_empty() {
                said.push_str(&format!(" These could not be unpacked: {}. Tell the person.", few(&left)));
            }
            let mut shown = after;
            shown["count"] = json!(names.len());
            Ok((said, shown))
        }).await
    }
}
