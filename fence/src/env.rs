//! What fenced programs find in their environment. It is written from nothing, because the person's own can
//! hold keys, and points at places they may use.

use std::collections::BTreeMap;

/// Copied from the person's when there. None of them hold secrets.
const KEPT: &[&str] = &[
    "SystemRoot", "SystemDrive", "windir", "ComSpec", "PATHEXT", "OS", "NUMBER_OF_PROCESSORS", "PROCESSOR_ARCHITECTURE", "PROCESSOR_IDENTIFIER",
    "PROCESSOR_LEVEL", "PROCESSOR_REVISION", "ProgramData", "ALLUSERSPROFILE", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "CommonProgramFiles",
    "CommonProgramFiles(x86)", "CommonProgramW6432", "PUBLIC", "PATH", "JAVA_HOME", "ANDROID_HOME", "ANDROID_SDK_ROOT", "DOTNET_ROOT", "GOROOT", "NVM_HOME",
    "NVM_SYMLINK", "VOLTA_HOME", "PNPM_HOME", "VULKAN_SDK", "QTDIR", "CMAKE_PREFIX_PATH", "VCPKG_ROOT", "LANG",
];

/// For what only a model reads.
const UNSEEN: &[(&str, &str)] = &[("NO_COLOR", "1"), ("TERM", "dumb"), ("CI", "true")];

/// Settings that keep tools from asking questions nobody can answer.
const SET: &[(&str, &str)] = &[
    ("PYTHONUTF8", "1"),
    ("PYTHONUNBUFFERED", "1"),
    ("PIP_DISABLE_PIP_VERSION_CHECK", "1"),
    ("PIP_NO_INPUT", "1"),
    ("npm_config_yes", "true"),
    ("npm_config_fund", "false"),
    ("npm_config_audit", "false"),
    ("npm_config_update_notifier", "false"),
    ("GIT_PAGER", "cat"),
    ("PAGER", "cat"),
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GCM_INTERACTIVE", "never"),
    ("DOTNET_CLI_TELEMETRY_OPTOUT", "1"),
    ("DOTNET_NOLOGO", "1"),
];

/// Tools that keep things in the personal folder are pointed at the project's private one.
const PLACES: &[(&str, &str)] = &[
    ("USERPROFILE", ""),
    ("HOME", ""),
    ("APPDATA", r"\AppData\Roaming"),
    ("LOCALAPPDATA", r"\AppData\Local"),
    ("TEMP", r"\Temp"),
    ("TMP", r"\Temp"),
    ("CARGO_HOME", r"\.cargo"),
    ("GRADLE_USER_HOME", r"\.gradle"),
    ("NUGET_PACKAGES", r"\.nuget"),
    ("DOTNET_CLI_HOME", ""),
    ("GOPATH", r"\go"),
];

/// Folders that must be there before a program starts.
pub const FOLDERS: &[&str] = &[r"AppData\Roaming", r"AppData\Local", "Temp"];

/// `person` is the environment Prometheus runs in, `home` the project's private folder, and `seen` whether the
/// person will see what the program shows.
pub fn build(person: &BTreeMap<String, String>, account: &str, home: &str, seen: bool) -> BTreeMap<String, String> {
    let find = |name: &str| person.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.clone());
    let mut out: BTreeMap<String, String> = KEPT.iter().filter_map(|k| Some((k.to_string(), find(k)?))).collect();
    let unseen = if seen { &[] } else { UNSEEN };
    out.extend(SET.iter().chain(unseen).map(|(k, v)| (k.to_string(), v.to_string())));
    out.extend(PLACES.iter().map(|(k, v)| (k.to_string(), format!("{home}{v}"))));
    // rustup's own folder is only read, so the person's is used
    if let Some(rustup) = find("RUSTUP_HOME").or_else(|| Some(format!(r"{}\.rustup", find("USERPROFILE")?))) {
        out.insert("RUSTUP_HOME".into(), rustup);
    }
    if let Some((drive, path)) = home.split_once(':') {
        out.insert("HOMEDRIVE".into(), format!("{drive}:"));
        out.insert("HOMEPATH".into(), path.into());
    }
    out.insert("USERNAME".into(), account.into());
    out
}

/// Folders of installed tools inside the person's own folder, which other accounts can't read by themselves.
pub fn tool_folders(person: &BTreeMap<String, String>) -> Vec<String> {
    let find = |name: &str| person.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim_end_matches('\\').to_string());
    let Some(own) = find("USERPROFILE").filter(|o| !o.is_empty()) else { return vec![] };
    let mut all: Vec<String> = find("PATH").unwrap_or_default().split(';').map(|p| p.trim().trim_matches('"').trim_end_matches('\\').to_string()).collect();
    all.extend(["JAVA_HOME", "ANDROID_HOME", "ANDROID_SDK_ROOT", "DOTNET_ROOT", "GOROOT", "NVM_HOME", "VOLTA_HOME", "PNPM_HOME", "RUSTUP_HOME", "VCPKG_ROOT"].iter().filter_map(|n| find(n)));
    all.extend([r"\.rustup", r"\AppData\Local\Programs", r"\AppData\Roaming\uv\python"].iter().map(|p| format!("{own}{p}")));
    let low = own.to_lowercase();
    let mut out: Vec<String> = vec![];
    for p in all {
        let l = p.to_lowercase();
        let deep = l.strip_prefix(&low).and_then(|r| r.strip_prefix('\\')).is_some_and(|r| !r.contains("..") && usable(r));
        if deep && !out.iter().any(|o| l == o.to_lowercase() || l.starts_with(&format!("{}\\", o.to_lowercase()))) {
            out.retain(|o| !o.to_lowercase().starts_with(&format!("{l}\\")));
            out.push(p);
        }
    }
    out
}

/// A PATH can hold anything. Whole personal folders are never opened because of it.
fn usable(rest: &str) -> bool {
    const TOO_WIDE: &[&str] = &["", "appdata", r"appdata\local", r"appdata\roaming", "documents", "desktop", "downloads", "onedrive", "pictures", "videos", "music", ".ssh", ".aws", ".cargo", ".config"];
    // Windows' own stand-ins for apps from its store; they don't work for another account
    !TOO_WIDE.contains(&rest) && !rest.starts_with(r"appdata\local\microsoft\windowsapps")
}

/// The name and address git writes in a commit, from the person's own settings file.
pub fn git_person(settings: &str) -> Vec<(String, String)> {
    let mut mine = false;
    let mut out = vec![];
    for line in settings.lines().map(str::trim) {
        if line.starts_with('[') {
            mine = line.eq_ignore_ascii_case("[user]");
        } else if let Some((k, v)) = line.split_once('=').filter(|_| mine) {
            let k = k.trim().to_lowercase();
            if k == "name" || k == "email" {
                out.push((k, v.trim().trim_matches('"').replace(['"', '\\'], "")));
            }
        }
    }
    out
}

/// The files belong to the person, which git would refuse without `safe`.
pub fn git_settings(person: &str) -> String {
    let user: String = git_person(person).iter().map(|(k, v)| format!("\t{k} = \"{v}\"\n")).collect();
    format!("[user]\n{user}[safe]\n\tdirectory = *\n[core]\n\tlongpaths = true\n[init]\n\tdefaultBranch = main\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person() -> BTreeMap<String, String> {
        [
            ("Path", r"C:\Windows;C:\Users\Ann\.cargo\bin;C:\Users\Ann\AppData\Local\Programs\Python\Python312\Scripts\;C:\Users\Ann\AppData\Roaming\npm;C:\Users\Ann;C:\Users\Anna\x;C:\Users\Ann\AppData\Local\Microsoft\WindowsApps;C:\Users\Ann\Documents"),
            ("USERPROFILE", r"C:\Users\Ann"),
            ("GITHUB_TOKEN", "abc"),
            ("SYSTEMROOT", r"C:\Windows"),
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .into()
    }

    #[test]
    fn keys_stay_out_and_places_are_its_own() {
        let e = build(&person(), "PrometheusAgent", r"C:\ProgramData\Prometheus\fence\homes\ab", false);
        assert!(!e.contains_key("GITHUB_TOKEN") && e["PATH"].contains(".cargo") && e["SystemRoot"] == r"C:\Windows");
        assert_eq!(e["TEMP"], r"C:\ProgramData\Prometheus\fence\homes\ab\Temp");
        assert_eq!((e["HOMEDRIVE"].as_str(), e["RUSTUP_HOME"].as_str()), ("C:", r"C:\Users\Ann\.rustup"));
    }

    #[test]
    fn only_folders_of_tools_are_opened() {
        assert_eq!(
            tool_folders(&person()),
            [r"C:\Users\Ann\.cargo\bin", r"C:\Users\Ann\AppData\Roaming\npm", r"C:\Users\Ann\.rustup", r"C:\Users\Ann\AppData\Local\Programs", r"C:\Users\Ann\AppData\Roaming\uv\python"]
        );
        assert!(tool_folders(&BTreeMap::new()).is_empty());
    }

    #[test]
    fn git_knows_who_the_person_is_and_nothing_else() {
        let s = git_settings("[core]\n name = x\n[user]\n\tname = Ann \"A\" B\n\temail=ann@example.com\n\tsigningkey = 1\n[credential]\n helper = store\n");
        assert!(s.starts_with("[user]\n\tname = \"Ann A B\"\n\temail = \"ann@example.com\"\n[safe]") && !s.contains("helper") && !s.contains("signingkey"), "{s}");
    }
}
