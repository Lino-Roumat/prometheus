//! What the screen can ask for about GitHub.

use super::bring::To;
use crate::calls::{answer, given, Id};
use crate::problem::{Problem, Result};
use crate::store::Project;
use crate::App;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;

#[derive(Deserialize)]
struct Link {
    id: String,
    repo: String,
}

impl App {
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
