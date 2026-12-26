//! Asking the directory about everybody who is connected (`fm_aktion::Channel::asks` says when, and what follows from the answer). It is asked
//! when the object is awake anyway: while it sleeps nothing reaches the sockets, so nothing has to wake it for this.
use super::{attached, now, Akteur, Attached};
use fm_directory::auth::standing::standing;
use fm_host::db::d1::D1Db;
use fm_rights::AccessSet;
use futures_util::future::{select, Either};
use std::{collections::BTreeMap, pin::pin, rc::Rc, time::Duration};
use worker::{Delay, Result};

/// So long the directory may take. Meanwhile nothing else happens in the object, and the platform would end it after 30 seconds.
const PATIENCE: Duration = Duration::from_secs(5);

impl Akteur {
    /// To be called before anything goes to the sockets or is taken from them.
    pub(super) async fn check_standing(self: &Rc<Self>) -> Result<()> {
        if self.with_host(None, |h| h.channel.asks(now()))? != Some(true) {
            return Ok(());
        }
        let akteur = Rc::clone(self);
        // frames that arrive meanwhile wait, so they keep their order (an `Err` in here would end the object)
        self.state
            .block_concurrency_while(async move {
                if let Err(e) = akteur.ask_directory().await {
                    worker::console_error!("standing: {e}");
                }
                Ok(())
            })
            .await
    }

    async fn ask_directory(&self) -> Result<()> {
        let connected: Vec<Attached> = self.state.get_websockets().iter().filter_map(attached).collect();
        let Some(first) = connected.first() else { return Ok(()) };
        let sessions: Vec<String> = connected.iter().map(|a| a.session.clone()).collect();
        let outs = match self.answer_of_directory(first, &sessions).await {
            Ok(live) => {
                let standing: BTreeMap<_, _> = connected.iter().map(|a| (a.id, live.get(&a.session).cloned())).collect();
                self.with_host(None, |h| h.channel.confirm(&standing, now()))?
            }
            Err(cause) => {
                worker::console_error!("the directory was not to be asked who is connected: {cause}");
                self.with_host(None, |h| h.channel.unanswered(now()))?
            }
        };
        self.carry_out(outs.unwrap_or_default());
        Ok(())
    }

    async fn answer_of_directory(&self, here: &Attached, sessions: &[String]) -> std::result::Result<BTreeMap<String, AccessSet>, String> {
        let db = D1Db(self.env.d1("DB").map_err(|e| e.to_string())?);
        let asked = pin!(standing(&db, now(), (&here.org, &here.aktion), sessions));
        match select(asked, pin!(Delay::from(PATIENCE))).await {
            Either::Left((answer, _)) => answer.map_err(|e| e.message),
            Either::Right(_) => Err("no answer in time".into()),
        }
    }
}
