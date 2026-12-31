//! Updates are the window's own business, everything else the service's (S-UI-005 R14).
//! Only Linux has a release to install.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use afe_lock_ui::screens::{Action, Backend, Model, Update};

pub struct Updating<B> {
    backend: B,
    found: Arc<Mutex<Option<Update>>>,
}

fn locked(found: &Mutex<Option<Update>>) -> MutexGuard<'_, Option<Update>> {
    found.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<B: Backend> Updating<B> {
    pub fn new(backend: B) -> Updating<B> {
        Updating {
            backend,
            found: Arc::default(),
        }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::sync::{Arc, Mutex};
    use std::thread;

    use afe_lock_core::{RELEASES, newer, tr};
    use afe_lock_desktop::install_linux::Home;
    use afe_lock_desktop::update;
    use afe_lock_ui::screens::Update;

    use super::locked;

    /// Off the screens' thread: it waits for the network.
    pub fn check(found: &Arc<Mutex<Option<Update>>>) {
        // A release would install itself over the app in use, not over a try-out copy.
        if afe_lock_desktop::is_try_out() {
            return;
        }
        let now = locked(found).clone();
        if !Update::may_check(now.as_ref()) {
            return;
        }
        *locked(found) = Update::checking(now);
        let found = found.clone();
        thread::spawn(move || {
            let answer = update::latest()
                .map(|latest| newer(&latest, env!("CARGO_PKG_VERSION")))
                .map_err(|error| error.to_string());
            let mut found = locked(&found);
            *found = Some(Update::checked(found.take(), answer));
        });
    }

    pub fn install(found: &Arc<Mutex<Option<Update>>>) {
        let Some(Update::Out(version)) = locked(found).clone() else {
            return;
        };
        *locked(found) = Some(Update::Busy(version.clone()));
        let found = found.clone();
        thread::spawn(move || {
            let done = match update::install(RELEASES, &version) {
                Ok(()) => Update::Done(version),
                Err(error) => Update::Failed(tr!("error.update_failed", error = error)),
            };
            *locked(&found) = Some(done);
        });
    }

    pub fn restart() -> Result<(), String> {
        let home = Home::of_user().map_err(|e| e.to_string())?;
        let mut started = home.restart().spawn().map_err(|e| e.to_string())?;
        // Collected if it ends first, as it does when it cannot open.
        thread::spawn(move || started.wait());
        Ok(())
    }
}

impl<B: Backend> Backend for Updating<B> {
    fn model(&self) -> Model {
        let mut model = self.backend.model();
        model.update = locked(&self.found).clone();
        model
    }

    fn new_id(&mut self, kind: &str) -> String {
        self.backend.new_id(kind)
    }

    #[cfg(target_os = "linux")]
    fn run(&mut self, action: Action) -> Result<Option<String>, String> {
        match action {
            Action::CheckUpdate => linux::check(&self.found),
            Action::Update => linux::install(&self.found),
            Action::Restart => linux::restart()?,
            other => return self.backend.run(other),
        }
        Ok(None)
    }

    #[cfg(not(target_os = "linux"))]
    fn run(&mut self, action: Action) -> Result<Option<String>, String> {
        if !matches!(action, Action::CheckUpdate) {
            return self.backend.run(action);
        }
        let why = afe_lock_core::tr!("view.get_new_versions", url = afe_lock_core::RELEASES);
        *locked(&self.found) = Some(Update::Failed(why));
        Ok(None)
    }

    fn tick(&mut self) {
        self.backend.tick();
    }
}
