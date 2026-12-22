use super::{llamacpp::LlamaCpp, lmstudio::LmStudio, ollama::Ollama, online, strata::Strata, Addresses, App, Look, Model, Place, Route};
use crate::problem::{Problem, Result};
use crate::secrets::Secrets;
use crate::store::{Service, Store};
use crate::wire::http;
use futures_util::future::join_all;
use serde::Serialize;
use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Answers now (an app), or has a key (a service).
    Ready,
    /// Installed but closed.
    Closed,
    /// It wants a key before it says anything.
    Locked,
    Trouble,
}

/// One line of the Models part of Settings, and one group of the model menu.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub place: Place,
    pub status: Status,
    pub problem: Option<Problem>,
    pub models: Vec<Model>,
    /// It was added by the person, so it can be removed.
    pub added: bool,
}

pub struct Hub {
    apps: Vec<Arc<dyn App>>,
    store: Arc<Store>,
    secrets: Arc<dyn Secrets>,
    /// How many answers each app can write at once, from the last look.
    at_once: Mutex<HashMap<String, usize>>,
}

const OPENING: Duration = Duration::from_secs(90);

impl Hub {
    pub fn new(store: Arc<Store>, secrets: Arc<dyn Secrets>, a: Addresses) -> Hub {
        let apps: Vec<Arc<dyn App>> =
            vec![Arc::new(Strata { addresses: a.strata }), Arc::new(Ollama { url: a.ollama }), Arc::new(LmStudio { url: a.lmstudio }), Arc::new(LlamaCpp { url: a.llamacpp })];
        Hub { apps, store, secrets, at_once: Mutex::default() }
    }

    fn app(&self, id: &str) -> Option<&Arc<dyn App>> {
        self.apps.iter().find(|a| a.id() == id)
    }

    fn service(&self, id: &str) -> Result<Service> {
        self.store.services()?.into_iter().find(|s| s.id == id).ok_or_else(|| Problem::new("service_gone"))
    }

    /// Looks at everything again. Apps that are not on this PC are left out.
    pub async fn sources(&self) -> Result<Vec<Source>> {
        let looks = join_all(self.apps.iter().map(|app| async move {
            let key = self.secrets.get(app.id()).unwrap_or(None);
            (app, app.look(key.as_deref()).await)
        }))
        .await;
        let mut out = vec![];
        for (app, look) in looks {
            if look.running || look.installed {
                out.push(self.describe(app.as_ref(), look)?);
            }
        }
        for s in self.store.services()? {
            let models = self.store.chosen_models(&s.id)?;
            out.push(Source { place: online::place(&s), id: s.id, kind: s.kind, name: s.name, status: Status::Ready, problem: None, models, added: true });
        }
        Ok(out)
    }

    fn describe(&self, app: &dyn App, look: Look) -> Result<Source> {
        let seen = format!("seen:{}", app.id());
        let mut models = look.models;
        if look.running && look.problem.is_none() {
            self.at_once.lock().unwrap().insert(app.id().into(), look.at_once);
            self.store.set_setting(&seen, &json!(models))?;
        } else if !look.running {
            // a closed app cannot list its models, but it can be opened when one of them is chosen
            models = self.store.setting(&seen)?.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
            models.iter_mut().for_each(|m: &mut Model| m.loaded = false);
        }
        let status = match &look.problem {
            _ if !look.running => Status::Closed,
            None => Status::Ready,
            Some(p) if p.code == "key_refused" => Status::Locked,
            Some(_) => Status::Trouble,
        };
        Ok(Source { id: app.id().into(), kind: app.id().into(), name: app.name().into(), place: Place::Local, status, problem: look.problem, models, added: false })
    }

    /// Finds a model by its key, from what is already known, without asking the apps again.
    pub fn model(&self, key: &str) -> Result<Model> {
        let gone = || Problem::new("model_missing");
        let (source, id) = key.split_once("::").ok_or_else(gone)?;
        let known: Vec<Model> = match self.app(source) {
            Some(_) => self.store.setting(&format!("seen:{source}"))?.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default(),
            None => self.store.chosen_models(source)?,
        };
        known.into_iter().find(|m| m.id == id).ok_or_else(gone)
    }

    /// How many answers this model's app can write at the same time.
    pub fn at_once(&self, model: &Model) -> usize {
        if self.app(&model.source).is_none() {
            return 8;
        }
        self.at_once.lock().unwrap().get(&model.source).copied().unwrap_or(1)
    }

    /// Makes a model ready to answer: opens its app and loads or switches to it when needed.
    /// `opening` is called if the app had to be opened.
    pub async fn prepare(&self, model: &Model, opening: impl Fn()) -> Result<(Route, Option<String>)> {
        let key = self.secrets.get(&model.source)?;
        let named = |p: Problem| p.app(&model.source_name).hide(key.as_deref());
        let Some(app) = self.app(&model.source) else {
            return Ok((online::route(&self.service(&model.source)?, model), key));
        };
        let route = match app.prepare(model, key.as_deref()).await {
            Err(p) if p.code == "not_running" => {
                opening();
                self.open(app.as_ref(), key.as_deref()).await.map_err(named)?;
                app.prepare(model, key.as_deref()).await
            }
            other => other,
        };
        Ok((route.map_err(named)?, key))
    }

    async fn open(&self, app: &dyn App, key: Option<&str>) -> Result<()> {
        app.start().map_err(|p| if p.code == "not_installed" { Problem::new("not_running") } else { p })?;
        let started = Instant::now();
        while started.elapsed() < OPENING {
            tokio::time::sleep(Duration::from_millis(800)).await;
            let look = app.look(key).await;
            // Strata answers a moment before it has read its list of models
            if look.running && (look.problem.is_some() || !look.models.is_empty()) {
                return Ok(());
            }
        }
        Err(Problem::new("did_not_open"))
    }

    pub async fn start(&self, id: &str) -> Result<()> {
        let app = self.app(id).ok_or_else(|| Problem::new("not_found"))?;
        self.open(app.as_ref(), self.secrets.get(id)?.as_deref()).await.map_err(|p| p.app(app.name()))
    }

    pub async fn free(&self, id: &str) -> Result<()> {
        let app = self.app(id).ok_or_else(|| Problem::new("not_found"))?;
        let key = self.secrets.get(id)?;
        app.free(key.as_deref()).await.map_err(|p| p.app(app.name()).hide(key.as_deref()))
    }

    /// Saves the key of an app on this PC, once it has been shown to work.
    pub async fn unlock(&self, id: &str, key: &str) -> Result<()> {
        let app = self.app(id).ok_or_else(|| Problem::new("not_found"))?;
        if let Some(p) = app.look(Some(key)).await.problem {
            return Err(p.app(app.name()).hide(Some(key)));
        }
        self.secrets.set(id, key)
    }

    /// Connects an online service. Nothing is saved unless the service accepts the key.
    pub async fn connect(&self, s: Service, key: &str) -> Result<Vec<Model>> {
        let s = Service { url: http::tidy_address(&s.url)?, ..s };
        let key = key.trim();
        let models = online::offered(&s, (!key.is_empty()).then_some(key)).await.map_err(|p| p.app(&s.name).hide(Some(key)))?;
        if !key.is_empty() {
            self.secrets.set(&s.id, key)?;
        }
        self.store.save_service(&s)?;
        Ok(models)
    }

    pub async fn offered(&self, id: &str) -> Result<Vec<Model>> {
        let s = self.service(id)?;
        online::offered(&s, self.secrets.get(id)?.as_deref()).await.map_err(|p| p.app(&s.name))
    }

    pub fn disconnect(&self, id: &str) -> Result<()> {
        self.store.remove_service(id)?;
        self.secrets.remove(id)
    }
}
