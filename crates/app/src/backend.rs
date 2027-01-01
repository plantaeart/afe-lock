//! The window's side of the service: the screens ask, the service does (S-DESK-004 R5).

use std::fs;
use std::path::Path;

use afe_lock_core::{LANGUAGES, tr};
use afe_lock_desktop::{Answer, Link, PROFILE_SAVED, Request, Response, new_id};
use afe_lock_ui::screens::{Action, Backend, Model, said};

use crate::view::view;

pub struct Remote<L: Link> {
    link: L,
    start: Box<dyn FnMut()>,
    model: Model,
}

impl<L: Link> Remote<L> {
    /// `start` starts the service when the user asks for it.
    pub fn new(link: L, start: impl FnMut() + 'static) -> Remote<L> {
        let mut remote = Remote {
            link,
            start: Box::new(start),
            model: Model::default(),
        };
        remote.fetch();
        remote
    }

    fn fetch(&mut self) {
        match self.link.call(&Request::State) {
            Some(Ok(Response::State(state))) => self.model = view(*state),
            // The colours stay: only the service knows them.
            _ => {
                self.model = Model {
                    offline: true,
                    look: self.model.look,
                    ..Model::default()
                };
            }
        }
    }

    /// Asks the service: what it says about it, or why it is refused.
    fn ask(&mut self, request: Request) -> Result<Option<String>, String> {
        let answer: Answer = self
            .link
            .call(&request)
            .unwrap_or_else(|| Err(tr!("error.no_answer").into()));
        match answer {
            Ok(Response::Done(text)) => Ok(text),
            Ok(Response::State(_)) => Ok(None),
            Err(refusal) => Err(said(refusal)),
        }
    }

    fn export(&mut self, path: &Path) -> Result<Option<String>, String> {
        let backup = self.ask(Request::Export)?.unwrap_or_default();
        fs::write(path, backup).map_err(|error| tr!("error.write_failed", error = error))?;
        Ok(Some(tr!("service.backup_written").into()))
    }

    fn import(&mut self, path: &Path) -> Result<Option<String>, String> {
        let backup =
            fs::read_to_string(path).map_err(|error| tr!("error.read_failed", error = error))?;
        self.ask(Request::Import(backup))
    }

    fn act(&mut self, action: Action) -> Result<Option<String>, String> {
        let set = |name: &str, value: &str| Request::Set {
            name: name.into(),
            value: value.into(),
        };
        let request = match action {
            Action::LockNow { profile, minutes } => Request::LockNow { profile, minutes },
            Action::Ask { target, emergency } => Request::Ask { target, emergency },
            Action::Confirm { target } => Request::Confirm { target },
            Action::Withdraw { target } => Request::Withdraw { target },
            Action::Open { profile, choice } => Request::Open { profile, choice },
            Action::Relock(id) => Request::Relock(id),
            Action::Rename { id, name } => Request::Rename { id, name },
            Action::SetHours { twelve } => set("hours", if twelve { "12" } else { "24" }),
            Action::SetLanguage(language) => {
                let code = LANGUAGES.iter().find(|l| l.0 == language);
                set("language", code.map_or("system", |l| l.1))
            }
            Action::SaveGroup(group) => Request::SaveGroup(group),
            Action::DeleteGroup(id) => Request::DeleteGroup(id),
            Action::SaveProfile(profile) => Request::SaveProfile(profile),
            Action::DeleteProfile(id) => Request::DeleteProfile(id),
            Action::Start(session) => Request::Start(session),
            Action::Stop(id) => Request::Stop(id),
            Action::Save(session) => Request::Save(session),
            Action::Forget(id) => Request::Forget(id),
            Action::SetLook(look) => {
                let [palette, mode] = crate::view::settings_of(look);
                self.ask(set("palette", palette))?;
                set("mode", mode)
            }
            Action::SetView(view) => set("view", crate::view::view_name(view)),
            Action::Export(path) => return self.export(&path),
            Action::Import(path) => return self.import(&path),
            Action::StartService => {
                (self.start)();
                return Ok(None);
            }
            // A phone or the window answers these itself, before they get here.
            Action::CheckUpdate
            | Action::Update
            | Action::Restart
            | Action::Allow(_)
            | Action::AllowLocalNetwork
            | Action::StopLocalNetwork
            | Action::CloseBlock { .. }
            | Action::ReadKey { .. }
            | Action::ScanCode => {
                return Ok(None);
            }
            Action::RemoveKey(method) => Request::RemoveKey(method),
            Action::Pair => Request::Pair,
            Action::CancelPair => Request::CancelPair,
            Action::Unpair(id) => Request::Unpair(id),
        };
        self.ask(request)
    }
}

impl<L: Link> Backend for Remote<L> {
    fn model(&self) -> Model {
        self.model.clone()
    }

    fn new_id(&mut self, kind: &str) -> String {
        format!("{kind}-{}", new_id())
    }

    fn run(&mut self, action: Action) -> Result<Option<String>, String> {
        let saved = match &action {
            Action::SaveProfile(profile) => Some(profile.id.clone()),
            _ => None,
        };
        let done = self.act(action);
        self.fetch();
        match (done, saved) {
            // Said from what the service holds now; any other answer is kept as it is.
            (Ok(Some(said)), Some(id)) if said == PROFILE_SAVED => {
                Ok(Some(self.model.after_saving(&id)))
            }
            (done, _) => done,
        }
    }

    fn tick(&mut self) {
        self.fetch();
    }
}
