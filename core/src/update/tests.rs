use super::*;
use crate::backup::copies;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

/// A place that publishes whatever the test wants.
#[derive(Default)]
struct Shop {
    newest: Mutex<Option<Release>>,
    closed: AtomicBool,
    broken: AtomicBool,
    fetched: AtomicUsize,
}

const WORDS: &[u8] = b"an installer";

fn release(version: &str) -> Release {
    Release { version: version.into(), size: WORDS.len() as u64, commit: "a".repeat(40), digest: hex(&Sha256::digest(WORDS)) }
}

#[async_trait]
impl Source for Shop {
    async fn latest(&self) -> Result<Option<Release>> {
        if self.closed.load(Relaxed) {
            return Err(Problem::new("update_network"));
        }
        Ok(self.newest.lock().unwrap().clone())
    }
    async fn fetch(&self, new: &Release, to: &Path, got: &(dyn Fn(u64) + Send + Sync)) -> Result<()> {
        self.fetched.fetch_add(1, Relaxed);
        got(new.size / 2);
        if self.broken.load(Relaxed) {
            return Err(invalid());
        }
        std::fs::write(to, WORDS)?;
        Ok(())
    }
}

struct Trial {
    root: tempfile::TempDir,
    shop: Arc<Shop>,
    said: Arc<Mutex<Vec<Stage>>>,
}

impl Trial {
    fn new() -> Self {
        Trial { root: tempfile::tempdir().unwrap(), shop: Arc::default(), said: Arc::default() }
    }
    fn folder(&self) -> PathBuf {
        self.root.path().join("updates")
    }
    fn data(&self) -> PathBuf {
        self.root.path().join("data")
    }
    /// The app opens.
    fn open(&self) -> Updates {
        let said = self.said.clone();
        Updates::new(self.folder(), self.shop.clone(), Arc::new(move |e| match e {
            Event::Update { update } => said.lock().unwrap().push(update.stage),
            other => panic!("{other:?}"),
        }))
    }
    fn publish(&self, version: &str) {
        *self.shop.newest.lock().unwrap() = Some(release(version));
    }
    fn said(&self) -> Vec<Stage> {
        std::mem::take(&mut self.said.lock().unwrap())
    }
}

fn ready(version: &str) -> Stage {
    Stage::Ready { version: version.into() }
}

#[test]
fn versions_are_compared_by_number() {
    assert!(newer("1.10.0", "1.9.9").unwrap());
    assert!(!newer("1.10.0", "1.10.0").unwrap());
    for bad in ["1.11.0-beta", "01.1.0", "1.1", "1.1.1.1", ""] {
        assert_eq!(newer(bad, "1.0.0"), Err(invalid()), "{bad}");
    }
}

#[tokio::test]
async fn a_new_version_is_fetched_once_and_waits_for_the_next_start() {
    let t = Trial::new();
    let app = t.open();
    assert_eq!(app.now().stage, Stage::Idle);
    app.look(true).await;
    assert_eq!(t.said(), [Stage::Looking, Stage::Current]);

    t.publish("99.0.0");
    app.look(false).await;
    let fetching = |percent| Stage::Fetching { version: "99.0.0".into(), percent };
    assert_eq!(t.said(), [fetching(0), fetching(50), ready("99.0.0")]);
    app.look(false).await;
    assert_eq!(t.said(), []);
    assert_eq!(t.shop.fetched.load(Relaxed), 1);

    // an even newer one takes its place, and until then the first one stays good
    t.publish("99.1.0");
    t.shop.broken.store(true, Relaxed);
    app.look(false).await;
    assert_eq!(t.said(), []);
    assert_eq!(t.open().now().stage, ready("99.0.0"));
    t.shop.broken.store(false, Relaxed);
    app.look(false).await;
    assert_eq!(t.said(), [ready("99.1.0")]);
    assert_eq!(t.open().now().stage, ready("99.1.0"));
    let left: Vec<_> = std::fs::read_dir(t.folder()).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(left, ["ready"], "nothing else is left behind");
}

#[tokio::test]
async fn trouble_is_only_told_to_someone_who_asked() {
    let t = Trial::new();
    let app = t.open();
    t.shop.closed.store(true, Relaxed);
    app.look(false).await;
    assert_eq!(t.said(), []);
    app.look(true).await;
    assert_eq!(t.said(), [Stage::Looking, Stage::Trouble { problem: Problem::new("update_network") }]);
    t.shop.closed.store(false, Relaxed);
    t.publish("99.0.0");
    t.shop.broken.store(true, Relaxed);
    app.look(true).await;
    assert_eq!(t.said().last(), Some(&Stage::Trouble { problem: invalid() }));
}

#[tokio::test]
async fn a_version_that_is_not_newer_is_thrown_away() {
    let t = Trial::new();
    let app = t.open();
    t.publish(CURRENT);
    app.look(false).await;
    assert_eq!(app.now().stage, Stage::Current);
    assert!(!t.folder().join("ready").join(shelf::SETUP).exists());
}

#[tokio::test]
async fn an_installer_that_was_changed_never_starts() {
    let t = Trial::new();
    t.publish("99.0.0");
    let app = t.open();
    app.look(false).await;
    std::fs::write(t.folder().join("ready").join(shelf::SETUP), b"another one!").unwrap();
    assert_eq!(app.start(), Err(invalid()));
    assert_eq!(t.open().now().stage, Stage::Idle, "it is fetched again");
    assert_eq!(t.open().now().went, None, "nothing was tried");
}

#[tokio::test]
async fn at_a_start_each_version_is_tried_once_after_a_copy() {
    let t = Trial::new();
    std::fs::create_dir_all(t.data()).unwrap();
    t.publish("99.0.0");
    let app = t.open();
    app.look(false).await;
    assert!(!app.at_start(&t.data()), "without data there is nothing to copy yet");

    let store = Store::open(&t.data().join("prometheus.db")).unwrap();
    store.set_setting("updates", &false.into()).unwrap();
    assert!(!app.at_start(&t.data()), "the person chooses the moment");
    assert!(copies(&t.data().join("copies")).is_empty());
    store.set_setting("updates", &true.into()).unwrap();
    drop(store);

    // the installer is only words here, so it can't start, but everything before that happened
    assert!(!app.at_start(&t.data()));
    assert_eq!(copies(&t.data().join("copies")).len(), 1);
    let again = t.open();
    assert_eq!(again.now().went, Some(Went { version: "99.0.0".into(), well: false }));
    assert_eq!(again.now().stage, ready("99.0.0"), "the button is still there");
    assert!(!again.at_start(&t.data()));
    assert_eq!(copies(&t.data().join("copies")).len(), 1);
    assert_eq!(t.open().now().went, None, "it is said once");
}

#[test]
fn the_new_version_says_that_it_is_there() {
    let t = Trial::new();
    std::fs::create_dir_all(t.folder()).unwrap();
    std::fs::write(t.folder().join("tried.json"), format!(r#"{{"version":"{CURRENT}","told":false}}"#)).unwrap();
    let app = t.open();
    assert_eq!(app.now().went, Some(Went { version: CURRENT.into(), well: true }));
    app.seen();
    assert_eq!(app.now().went, None);
    assert_eq!(t.open().now().went, None);
}
