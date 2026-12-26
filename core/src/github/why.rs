//! How the outcome of a tool is told to the model and to the person.

use crate::problem::Problem;
use crate::tools::Outcome;
use serde_json::{json, Value};

/// What the model is told when something did not work.
pub fn why(p: &Problem) -> String {
    let detail = p.detail.as_deref().unwrap_or("");
    let said = match p.code.as_str() {
        "github_not_connected" | "github_signed_out" => "The person has to connect GitHub again, in Settings under Connectors.",
        "github_not_allowed" => "GitHub does not let Prometheus do this. The person can check in Settings, under Connectors, that this repository was chosen.",
        "github_permission" => "GitHub needs the person's yes first, because Prometheus asks for more than when they connected it. Give them this address, where they accept the new permissions. After that it works.",
        "github_archived" => "This repository is archived, so nothing in it can change. If the person wants to go on with it, change_repository can open it again.",
        "github_draft" => "This pull request is still marked as a draft. The person can mark it as ready on GitHub first.",
        "github_clash" => "It clashes with what changed since in the version it goes into, so GitHub can't merge it. Tell the person. One way out: get_latest with \"main\", make the same change there again, and send it as a new pull request.",
        "github_moved" => "Something was added to this pull request while the person was deciding, so it was not merged. Look at what is new, then ask again.",
        "github_unmerged" => "GitHub would not merge it. Tell the person what it said.",
        "github_workflow_merge" => "This pull request changes how GitHub builds and tests the project (.github/workflows), and Prometheus has no permission for that. The person can merge it on GitHub, or accept the permission for workflows.",
        "github_name" => "GitHub takes only letters, digits, and the signs - _ . in the name of a repository, and at most 100 of them.",
        "github_name_own" => "Prometheus can only make repositories in the person's own account. Give the name without another owner.",
        "github_same" => "It is like that already, so there was nothing to change.",
        "github_name_taken" => "The person already has a repository with this name. Ask for another name.",
        "github_not_yours" => "Only the owner of this repository can change that.",
        "github_huge" => "GitHub takes no files over 100 MB. Add this one to .gitignore, or make it smaller.",
        "github_made_empty" => "The new repository is on GitHub, but the project's files did not get there, so it is empty. Use create_repository with the same name to try again.",
        "github_made" => "The new repository is on GitHub with everything in it, but the project's folder could not be connected to it. The person can choose it on the project's page.",
        "github_partial" => "GitHub did not return a complete, consistent list. Do not claim all tests passed or that a file is unchanged. Check the pull request on GitHub.",
        "github_missing" => "There is nothing like that on GitHub, or Prometheus may not see it.",
        "github_busy" => "GitHub takes no more questions for a while. Go on without it, or tell the person to try again later.",
        "github_foreign" => "This pull request comes from someone else's copy of the repository. It can be read, but not brought into the folder.",
        "github_over" => "This pull request is no longer open. Get the main version instead.",
        "github_merged" => "The pull request this folder was on is merged. Use get_latest with \"main\" first: what is new in the folder stays. Then send again, as a new pull request.",
        "github_closed" => "The pull request this folder was on was closed without merging. Ask the person whether to go on with it, or use get_latest with \"main\" and send a new one.",
        "github_too_many" => "Far too many files would be sent. Most likely something was built or downloaded into the project. Add those folders to .gitignore, then try again.",
        "github_workflow" => "GitHub does not let Prometheus change files in .github/workflows. Undo that change and tell the person.",
        "github_half" => "The changes are on GitHub in a branch of their own, but the pull request was not made. Try again with the same title.",
        "github_pushed" => "GitHub received the branch, but the local checkout could not be updated. Check the branch on GitHub before retrying.",
        "github_review_size" => "The full text preview exceeds the 2 MB limit. Split the changes into smaller pull requests.",
        "github_staging" => "A staged edit differs from the working file. Resolve the staging difference in Git first.",
        "github_sensitive" => "A tracked file that may contain passwords changed. Review it locally and exclude the change before sending.",
        "github_sensitive_new" => "A file that may contain passwords is taken out, and there are new files beside it. Send the removal in a pull request of its own. Only .gitignore and files like .env.example may come along.",
        "github_changed" => "The project changed while the person was deciding, so nothing was sent. Look at what is different, then try again.",
        "folder_behind" => "Someone added to this pull request on GitHub. Use get_latest first, then send again.",
        "folder_apart" => "This branch has changes here and other changes on GitHub, and they were not put together. Tell the person. Do not try to repair it by force.",
        "folder_clash" => "Nothing was changed, because files with changes that were not sent are in the way. Send those changes first, or ask the person what to do with them.",
        "folder_unfinished" => "Git is in the middle of something in this folder, such as a merge. It has to be finished or stopped first.",
        "folder_locked" => "Another program is using git in this folder. Try again in a moment.",
        "github_no_copy" => "The folder is no longer a copy of the repository. Tell the person to check it on the project's page.",
        "unreachable" | "timed_out" => "GitHub could not be reached. Tell the person to check the internet connection.",
        _ => return format!("This did not work ({}). {detail}", p.code),
    };
    if detail.is_empty() { said.into() } else { format!("{said} [{detail}]") }
}

pub fn broke(p: Problem, mut shown: Value) -> Outcome {
    let said = why(&p);
    shown["problem"] = json!(p);
    Outcome::failed(said, shown)
}

pub fn together(mut a: Value, b: &Value) -> Value {
    if let (Some(a), Some(b)) = (a.as_object_mut(), b.as_object()) {
        a.extend(b.clone());
    }
    a
}
