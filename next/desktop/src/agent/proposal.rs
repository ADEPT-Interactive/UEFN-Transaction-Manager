//! A reviewable, single-use approval for one migration, separate from disk save.
use super::{contract, secret, Agent};
use crate::model::Draft;
use std::time::{Duration, Instant};
use utm::{adoption, catalog::Result, edit, json, Value};

pub(super) struct Proposal {
    pub(super) activity: String,
    pub(super) revision: u64,
    pub(super) until: Instant,
    key: String,
    mode: String,
    request: Value,
    details: Value,
    approved: bool,
    previewed: bool,
}

impl Proposal {
    pub(super) fn stage(
        activity: &Value,
        d: &Draft,
        args: &Value,
        review: &Value,
        until: Instant,
    ) -> Result<Self> {
        let mode = edit::text(&activity["operation"]);
        if activity["mode"] != "mutating" || !contract::migration(mode) {
            return Err("MIGRATION_ACTIVITY_REQUIRED".into());
        }
        Ok(Self {
            key: secret()?,
            activity: edit::text(&activity["activityId"]).to_owned(),
            revision: d.revision,
            until,
            mode: mode.to_owned(),
            request: adoption::journal(args, d.managed_filename())?,
            details: json!({"review":review["review"],"identities":review["identityEvidence"],"count":review["parity"]["entries"],"retired":review["catalog"]["retiredVerseKeys"]}),
            approved: false,
            previewed: false,
        })
    }
    pub(super) fn status(&self, d: &Draft) -> Option<Value> {
        let now = Instant::now();
        (self.revision==d.revision&&now<self.until).then(||json!({
            "id":self.key,"mode":self.mode,"approved":self.approved,
            "seconds":self.until.saturating_duration_since(now).as_secs(),"records":self.details["count"]
        }))
    }
    pub(super) fn verify(&self, d: &Draft, activity: &Value, args: &Value) -> Result<()> {
        if !self.approved
            || self.status(d).is_none()
            || activity["activityId"] != self.activity
            || activity["operation"] != self.mode
            || self.request != adoption::journal(args, d.managed_filename())?
        {
            return Err("MIGRATION_REVIEW_REQUIRED".into());
        }
        Ok(())
    }
}
impl Agent {
    pub fn proposal(&mut self, d: &Draft, key: &str, decision: Option<bool>) -> Result<Value> {
        self.expire();
        let revision = self.revision(d);
        let Some(p) = self
            .proposal
            .as_mut()
            .filter(|p| p.key == key && p.status(d).is_some())
        else {
            return Err(
                "The proposal expired or changed. Ask the client to preview it again.".into(),
            );
        };
        if !d.source_current()? {
            return Err("Review the current project first.".into());
        }
        match decision {
            None => {
                p.previewed = true;
                let mut view = p.details.clone();
                view["proposal"] = p.status(d).ok_or("Review expired.")?;
                view["project"] = self.project["projectFile"].clone();
                view["revision"] = json!(revision);
                view["parity"] = p.request["migration"]["parity"].clone();
                Ok(view)
            }
            Some(false) => {
                self.proposal = None;
                Ok(json!({"declined":true}))
            }
            Some(true) => {
                if !p.previewed || p.approved {
                    return Err("Review the proposed changes first.".into());
                }
                p.approved = true;
                p.until = p.until.min(Instant::now() + Duration::from_secs(30));
                Ok(json!({"approved":true,"writes":false}))
            }
        }
    }
}
