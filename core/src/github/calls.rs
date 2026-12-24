//! What the screen can ask for about GitHub.

use super::bring::To;
use crate::calls::{answer, given, Id};
use crate::problem::{Problem, Result};
use crate::store::Project;
use crate::App;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tokio::runtime::Handle;

#[derive(Deserialize)]
struct Link {
    id: String,
    repo: String,
}

/// A new repository, for a project that has none.
#[derive(Deserialize)]
struct New {
    id: String,
    name: String,
    #[serde(default)]
    about: String,
    private: bool,
    /// What the person saw of the project's files.
    mark: Option<String>,
}

impl App {
    /// The folder that goes to GitHub with a new repository. None when the project works on one already.
    fn unsent(&self, project: &str) -> Result<Option<PathBuf>> {
        let project = self.store.project(project)?;
        Ok(project.folder.filter(|_| project.repo.is_none()).map(PathBuf::from))
    }

    pub(crate) async fn github_call(&self, name: &str, args: Value) -> Result<Value> {
        let (store, github) = (&self.store, &self.github);
        match name {
            "github" => github.status(),
            "connect_github" => answer(github.connect().await?),
            "wait_github" => github.wait().await,
            "cancel_github" => {
                github.cancel();
                Ok(Value::Null)
            }
            "disconnect_github" => answer(github.disconnect()?),
            "github_repos" => answer(github.repos().await?),
            "link_repo" => {
                let l: Link = given(args)?;
                let folder = self.folder_of(&l.id)?.ok_or_else(|| Problem::new("github_no_copy"))?;
                let repo = github.link(Path::new(&folder), &l.repo).await?;
                answer(store.set_project_repo(&l.id, Some(&repo))?)
            }
            "look_new_repo" => github.first_look(self.unsent(&given::<Id>(args)?.id)?).await,
            "create_repo" => {
                let n: New = given(args)?;
                self.check_quiet(&store.project(&n.id)?)?;
                let new = github.prepare_new(&n.name, &n.about, n.private, self.unsent(&n.id)?).await?;
                if new.first.as_ref().map(|f| f.mark()) != n.mark {
                    return Err(Problem::new("github_changed"));
                }
                let (github, runtime, id) = (github.clone(), Handle::current(), n.id.clone());
                let (repo, _) = super::work(move || github.make(new, Some(&id), &runtime)).await?;
                answer(json!({ "repo": repo.name, "project": store.project(&n.id)? }))
            }
            "leave_repo" => answer(store.set_project_repo(&given::<Id>(args)?.id, None)?),
            "repo_state" => github.here(&store.project(&given::<Id>(args)?.id)?).await,
            "latest_repo" => {
                let project = store.project(&given::<Id>(args)?.id)?;
                self.check_quiet(&project)?;
                let now = github.latest(&project, To::Stay).await?;
                answer(json!({ "project": store.project(&project.id)?, "files": now.files }))
            }
            "stop_download" => {
                github.stop_download(&given::<Id>(args)?.id);
                Ok(Value::Null)
            }
            _ => Err(Problem::new("bad_request").detail(name)),
        }
    }

    /// Puts a repository on this PC for a project. Not part of `call`: only the person chooses where, in a
    /// window of the app.
    pub async fn download_repo(&self, project: &str, repo: &str, parent: &Path) -> Result<Value> {
        self.store.project(project)?;
        let (folder, repo) = self.github.download(project, repo, parent, |to| self.agent.check_folder(to)).await?;
        self.move_to(project, Some(&folder))?;
        answer(self.store.set_project_repo(project, Some(&repo))?)
    }

    /// Files must not change under an answer that works with them.
    fn check_quiet(&self, project: &Project) -> Result<()> {
        for chat in self.answers.busy_chats() {
            if let Some(other) = self.store.chat(&chat)?.project_id {
                if self.store.project(&other)?.folder == project.folder {
                    return Err(Problem::new("project_busy"));
                }
            }
        }
        Ok(())
    }
}
