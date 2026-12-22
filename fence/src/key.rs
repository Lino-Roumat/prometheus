//! Each project has a key of its own, so that a program in one project can't write in another.

use sha2::{Digest, Sha256};

pub struct Key {
    /// Names its private folder.
    pub name: String,
    /// The identifier that is allowed to write. It belongs to no account.
    pub sid: String,
}

/// `project` as Windows writes it. Capital letters make no difference there.
pub fn of(project: &str) -> Key {
    let hash = Sha256::digest(format!("prometheus fence {}", project.trim_end_matches('\\').to_lowercase()));
    let part = |n: usize| u32::from_be_bytes([hash[n], hash[n + 1], hash[n + 2], hash[n + 3]]);
    Key { name: hash[..8].iter().map(|b| format!("{b:02x}")).collect(), sid: format!("S-1-5-21-{}-{}-{}-{}", part(8), part(12), part(16), part(20)) }
}

/// Allowed for what every fenced program needs, such as its desktop. Belongs to no account either.
pub const COMMON: &str = "S-1-5-21-1886547819-1701998962-1953461349-1717922915";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_project_has_its_own() {
        let (a, b) = (of(r"C:\Users\x\Boat"), of(r"C:\Users\x\Boat 2"));
        assert!(a.sid != b.sid && a.name != b.name && a.name.len() == 16);
        assert_eq!(of(r"c:\users\X\boat\").sid, a.sid);
    }
}
