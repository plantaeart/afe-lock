//! Updates are the window's own business, everything else the service's (S-UI-005 R14).
//! Only Linux has a release to install.

use std::sync::{Arc, Mutex, PoisonError};

use afe_lock_ui::screens::{Action, Backend, Model, Update};

pub struct Updating<B> {
    backend: B,
    found: Arc<Mutex<Option<Update>>>,
}

impl<B: Backend> Updating<B> {
    pub fn new(backend: B) -> Updating<B> {
        Updating {
            backend,
            found: Arc::default(),
        }
    }

    fn found(&self) -> Option<Update> {
        let found = self.found.lock();
        found.unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// Off the screens' thread: both wait for the network.
#[cfg(target_os = "linux")]
fn apart(
    found: &Arc<Mutex<Option<Update>>>,
    work: impl FnOnce() -> Option<Update> + Send + 'static,
) {
    let found = found.clone();
    std::thread::spawn(move || {
        let now = work();
        *found.lock().unwrap_or_else(PoisonError::into_inner) = now;
    });
}

impl<B: Backend> Backend for Updating<B> {
    fn model(&self) -> Model {
        let mut model = self.backend.model();
        model.update = self.found();
        model
    }

    fn new_id(&mut self, kind: &str) -> String {
        self.backend.new_id(kind)
    }

    #[cfg(target_os = "linux")]
    fn run(&mut self, action: Action) -> Result<Option<String>, String> {
        use afe_lock_core::newer;
        use afe_lock_desktop::update;

        match (action, self.found()) {
            // An update under way or done is not looked for again.
            (Action::CheckUpdate, Some(Update::Busy | Update::Done)) => {}
            (Action::CheckUpdate, _) => apart(&self.found, || {
                let latest = update::latest().ok()?;
                newer(&latest, env!("CARGO_PKG_VERSION")).map(Update::Out)
            }),
            (Action::Update, Some(Update::Out(version))) => self.install(version),
            (Action::Update, Some(Update::Failed(_))) => {
                // The version is asked for again: it may be newer by now.
                apart(&self.found, || match update::latest() {
                    Ok(latest) => newer(&latest, env!("CARGO_PKG_VERSION")).map(Update::Out),
                    Err(error) => Some(Update::Failed(error.to_string())),
                });
            }
            (Action::Update, _) => {}
            (other, _) => return self.backend.run(other),
        }
        Ok(None)
    }

    #[cfg(not(target_os = "linux"))]
    fn run(&mut self, action: Action) -> Result<Option<String>, String> {
        self.backend.run(action)
    }

    fn tick(&mut self) {
        self.backend.tick();
    }
}

#[cfg(target_os = "linux")]
impl<B: Backend> Updating<B> {
    fn install(&mut self, version: String) {
        *self.found.lock().unwrap_or_else(PoisonError::into_inner) = Some(Update::Busy);
        apart(&self.found, move || {
            let done = afe_lock_desktop::update::install(afe_lock_core::RELEASES, &version);
            Some(done.map_or_else(|e| Update::Failed(e.to_string()), |()| Update::Done))
        });
    }
}
