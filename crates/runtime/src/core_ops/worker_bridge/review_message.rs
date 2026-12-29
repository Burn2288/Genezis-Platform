//! Explicit FT review of one linked message. No offset, sending or sanctions.
use super::*;
use crate::core_ops::{ft_access, ft_commands, rule_editor::{group_review, model::RuleEditorCapability::{RulePublish, RuleRead}}};
use crate::rules::shared::{check_published_review, evaluate_published_review};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const DENY: WorkerBridgeError = WorkerBridgeError::Forbidden("FT_REVIEW_DENIED");
const REMOTE: WorkerBridgeError = WorkerBridgeError::Unavailable("FT_REVIEW_UNAVAILABLE");

#[derive(Deserialize)]
#[serde(tag="op", rename_all="snake_case", deny_unknown_fields)]
pub(crate) enum Request {
    ReviewGroupMessage { project_id:String, resource_id:String, rule_id:String, rule_version:u64, chat_id:String, message_id:i64 },
    GroupReviewHistory { project_id:String, resource_id:String, rule_id:String, rule_version:u64 },
    MarkGroupReviewed { project_id:String, resource_id:String, rule_id:String, rule_version:u64, event:String },
}

pub(crate) struct ObservedMessage {
    event:String, project:String, resource:String, subject:String, text:String, at:i64,
}
impl ObservedMessage {
    pub(crate) fn event_id(&self)->&str { &self.event }
    pub(crate) fn project_id(&self)->&str { &self.project }
    pub(crate) fn resource_id(&self)->&str { &self.resource }
    pub(crate) fn subject_id(&self)->&str { &self.subject }
    pub(crate) fn text(&self)->&str { &self.text }
    pub(crate) fn sent_at(&self)->i64 { self.at }
}

impl DurableWorkerService {
    pub(crate) async fn review_group_message(&self, cookie:&str, req:Request) -> Result<Value, WorkerBridgeError> {
        let (project,resource,id,v) = match &req {
            Request::ReviewGroupMessage{project_id,resource_id,rule_id,rule_version,..}
            | Request::GroupReviewHistory{project_id,resource_id,rule_id,rule_version}
            | Request::MarkGroupReviewed{project_id,resource_id,rule_id,rule_version,..}
                => (project_id.as_str(),resource_id.as_str(),rule_id.as_str(),*rule_version),
        };
        for key in [project,resource,id] {validate_opaque_id(Some(key),"FT_INVALID_SELECTOR")?;}
        let WorkerExecutor::Pilot(executor) = &self.executor else { return Err(DENY) };
        self.pilot_ports()?;
        let mut observed = None;
        for _ in 0..2 {
            let (mut uow, actor) = self.begin_authenticated_uow(cookie, 0).await?;
            let mut locked = mfa_store::lock(&mut uow, &actor).await.map_err(map_mfa_error)?;
            let clock = uow.db_utc().await.map_err(|_| WorkerBridgeError::Unavailable("DB_CLOCK_FAILED"))?;
            let now = clock.value().timestamp();
            if crate::core_ops::ft_projects::is_archived(&locked.state,project) {return Err(DENY)}
            let state = &locked.state;
            let owner = uow.current_telegram_provider_subject(&actor, &clock).await.map_err(|_| DENY)?
                .telegram_user_id(&actor, &uow, &clock).map_err(|_| DENY)?;
            let policy = ft_access::load(&self.config.secrets_dir, "pilot").map_err(|_| DENY)?.ok_or(DENY)?;
            policy.authorize(owner).map_err(|_| DENY)?;
            if ![RuleRead,RulePublish].into_iter().all(|cap| state.rule_editor.has_capability(project,actor.subject_id(),cap)) {
                return Err(DENY);
            }
            let expected = ft_commands::rule_target(state, &actor, &mut uow, &clock, project, resource)
                .await.map_err(|_| DENY)?;
            let published = check_published_review(state,project,resource,id,v).map_err(|_| DENY)?;
            let history = |s:&crate::core_ops::rule_editor::model::RuleEditorState,status:&str|
                json!({"status":status,"history":group_review::history(s,project,resource,id,v)});
            let (link, msg) = match &req {
                Request::GroupReviewHistory{..} => {
                    let result = history(&state.rule_editor, "HISTORY");
                    uow.rollback().await.map_err(|_| REMOTE)?;
                    return Ok(result);
                }
                Request::MarkGroupReviewed{event,..} => {
                    group_review::record(&mut locked.state.rule_editor,project,resource,id,v,event,actor.subject_id(),now,true).ok_or(DENY)?;
                    let result = history(&locked.state.rule_editor,"HISTORY");
                    self.persist_live_phase(uow,&actor,locked,"FT.review.mark.v1").await?;
                    return Ok(result);
                }
                Request::ReviewGroupMessage{chat_id,message_id,..} => (chat_id,*message_id),
            };
            let b = state.byob.bindings.get(&expected.binding_id).ok_or(DENY)?;
            let g = state.byob.resources.records.get(resource).ok_or(DENY)?;
            let bot = b.bot_id.parse::<u64>().map_err(|_| DENY)?;
            let chat = g.provider_chat_id.parse::<i64>().map_err(|_| DENY)?;
            if msg <= 0 || chat >= 0 || link != &g.provider_chat_id || !link.starts_with("-100") || bot == 0 { return Err(DENY); }
            let pin = (expected.clone(), bot, chat, g.version, b.ownership_epoch, owner, actor.session_id().to_owned(),published);
            if let Some((prior, uid, message)) = observed.take() {
                if pin != prior { return Err(DENY); }
                policy.authorize(uid).map_err(|_|DENY)?;
                let matched = evaluate_published_review(state,project,resource,id,v,&message).map_err(|_| DENY)?;
                let status = if matched {
                    let fresh = group_review::record(&mut locked.state.rule_editor,project,resource,id,v,
                        message.event_id(),actor.subject_id(),now,false).ok_or(DENY)?;
                    if fresh { "MATCH" } else { "ALREADY_REVIEWED" }
                } else { "NO_MATCH" };
                let result = history(&locked.state.rule_editor,status);
                self.persist_live_phase(uow,&actor,locked,"FT.review.result.v1").await?;
                return Ok(result);
            }
            let pending = rotation::prepare_live_credential(&self.custody,&state.byob,&state.authority,&actor,&uow,&expected,&clock).map_err(|_| DENY)?;
            pending.ensure_for(b,&uow).map_err(|_| DENY)?;
            let empty = history(&state.rule_editor,"NOT_FOUND");
            let (receipt,_) = self.persist_live_phase(uow,&actor,locked,"FT.review.prepare.v1").await?;
            let mut db = self.open_connection().await?.0;
            crate::event_inbox::shared::ft_command_worker::lease(&mut db,bot).await.map_err(Self::ft_poll_error)?;
            let client = executor.provider_client();
            let data = pending.release(&receipt).map_err(|_| DENY)?.expose(|token| -> Result<_,WorkerBridgeError> {
                let me = client.get_me(token).map_err(|_|REMOTE)?;
                let admin = client.get_chat_member(token,chat,bot).map_err(|_|REMOTE)?;
                if me["id"].as_u64()!=Some(bot) || me["is_bot"]!=true || admin["user"]["id"].as_u64()!=Some(bot)
                    || admin["user"]["is_bot"]!=true || admin["status"]!="administrator" {return Err(DENY);}
                let updates = client.call_method(token,"getUpdates",&json!({"limit":100,"timeout":0})).map_err(|_|REMOTE)?;
                let mut hits=updates.as_array().ok_or(REMOTE)?.iter().filter(|r|
                    r["message"]["chat"]["id"].as_i64()==Some(chat) && r["message"]["message_id"].as_i64()==Some(msg));
                let Some(row)=hits.next() else {return Ok(None)};
                let m=&row["message"];
                let uid=m["from"]["id"].as_u64().ok_or(DENY)?;
                let at=m["date"].as_i64().ok_or(DENY)?;
                if hits.next().is_some() || !row["update_id"].as_u64().is_some_and(|n|n>0)
                    || uid==owner || uid==0 || m["from"]["is_bot"]!=false || m["chat"]["type"]!="supergroup"
                    || ["sender_chat","via_bot","forward_origin","edit_date"].iter().any(|k|m.get(*k).is_some())
                    || at<published || at>now || now.saturating_sub(at)>900 {return Err(DENY);}
                policy.authorize(uid).map_err(|_|DENY)?;
                let text=m["text"].as_str().filter(|t|!t.is_empty()&&t.len()<=1024).ok_or(DENY)?;
                let event=format!("{:x}",Sha256::digest(format!("ft-review/{bot}/{chat}/{msg}")));
                Ok(Some((uid,ObservedMessage{event,project:project.into(),resource:resource.into(),
                    subject:crate::core_ops::telegram_auth::telegram_subject_id(uid),text:text.into(),at})))
            }).map_err(|_|DENY)??;
            let Some((uid,message))=data else {return Ok(empty)};
            observed=Some((pin,uid,message));
        }
        Err(DENY)
    }
}
