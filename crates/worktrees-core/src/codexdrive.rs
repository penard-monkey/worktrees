//! Reading a lane's Codex through its app-server instead of its screen.
//!
//! A lane started by `worktrees codex-lane` (`codexlane`) has a private server
//! whose `thread/read` answers, structured and with no subscription, what the
//! screen and the rollout used to be read for: whether the turn is running,
//! waiting on an approval or on a question, or failed, and the model and the
//! effort in force (measured on 0.174.0, `fixtures/codex-appserver/0.174.0/`).
//!
//! Nothing here types into a pane. A lane with no server (launched before the
//! move, or fallen back to the screen) answers `None`, and every caller keeps
//! its screen path for it.

use crate::codexlane::{self, Mode};
use crate::codexrpc::Rpc;
use serde_json::{json, Value};
use std::time::Duration;

/// `thread.status` of the protocol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// Between turns.
    Idle,
    /// A turn is running; `flags` are `activeFlags` (`waitingOnApproval`,
    /// `waitingOnUserInput`, …). Any `waitingOn…` flag is a person's turn.
    Active { flags: Vec<String> },
    /// The thread ended in a system error.
    SystemError,
    /// A status this build does not know (the protocol grew): never guessed.
    Other(String),
}

impl Status {
    /// The person the lane is waiting on, in words, or `None`.
    pub fn waiting(&self) -> Option<&'static str> {
        let Status::Active { flags } = self else { return None };
        if flags.iter().any(|f| f == "waitingOnApproval") {
            Some("waiting on an approval")
        } else if flags.iter().any(|f| f == "waitingOnUserInput") {
            Some("waiting on a question")
        } else if flags.iter().any(|f| f.starts_with("waitingOn")) {
            Some("waiting on you")
        } else {
            None
        }
    }
}

/// The status in a `thread` object (or a `thread/status/changed` payload's
/// `status`). A missing status is `Other("")`, not a guess.
pub fn status_of(v: &Value) -> Status {
    match v["type"].as_str() {
        Some("idle") => Status::Idle,
        Some("active") => Status::Active {
            flags: v["activeFlags"].as_array().map(|a| a.iter().filter_map(|f| f.as_str().map(str::to_string)).collect()).unwrap_or_default(),
        },
        Some("systemError") => Status::SystemError,
        Some(o) => Status::Other(o.to_string()),
        None => Status::Other(String::new()),
    }
}

/// What a lane's server says about its thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    pub thread: String,
    pub status: Status,
    pub model: Option<String>,
    pub effort: Option<String>,
}

/// The lane's thread in a `thread/read` answer.
pub fn info_from(thread: &Value) -> Option<Info> {
    Some(Info {
        thread: thread["id"].as_str()?.to_string(),
        status: status_of(&thread["status"]),
        model: thread["model"].as_str().map(str::to_string),
        effort: thread["reasoningEffort"].as_str().map(str::to_string),
    })
}

const WAIT: Duration = Duration::from_millis(1500);

/// A connection to the lane's server, and its thread: the loaded one that is
/// not an ephemeral side thread (the title generator a first turn starts).
pub struct Conn {
    pub rpc: Rpc,
    pub thread: String,
}

/// Connect to the server of tmux session `session`'s lane.
pub fn connect(session: &str) -> Result<Conn, String> {
    let Some(Mode::AppServer { sock, .. }) = codexlane::mode(session) else {
        return Err("this worker has no app-server".into());
    };
    let mut rpc = Rpc::connect(&sock, WAIT)?;
    let loaded = rpc.call("thread/loaded/list", json!({}), WAIT)?;
    for id in loaded["data"].as_array().into_iter().flatten().filter_map(|i| i.as_str()) {
        let t = rpc.call("thread/read", json!({"threadId": id}), WAIT)?;
        if t["thread"]["ephemeral"].as_bool() != Some(true) {
            return Ok(Conn { rpc, thread: id.to_string() });
        }
    }
    Err("the server holds no thread yet".into())
}

/// The lane's state through its server; `None` when it has none or it does not
/// answer (the caller then reads the screen, and says so).
pub fn info(session: &str) -> Option<Info> {
    let mut c = connect(session).ok()?;
    let t = c.rpc.call("thread/read", json!({"threadId": c.thread}), WAIT).ok()?;
    info_from(&t["thread"])
}

/// The id of the turn that is running, from `thread/turns/list`'s newest page.
pub fn running_turn(c: &mut Conn) -> Result<Option<String>, String> {
    let r = c.rpc.call("thread/turns/list", json!({"threadId": c.thread, "limit": 1, "sortDirection": "desc"}), WAIT)?;
    Ok(r["data"]
        .as_array()
        .and_then(|a| a.first())
        .filter(|t| t["status"] == "inProgress")
        .and_then(|t| t["id"].as_str())
        .map(str::to_string))
}

/// Subscribe this connection to the thread, so approvals reach it as well as
/// the terminal (measured: a connection that only calls `turn/start` hears none).
/// A thread with no turn yet has no rollout and cannot be resumed; that is not
/// an error, there is nothing to hear yet.
pub fn subscribe(c: &mut Conn) {
    let _ = c.rpc.call("thread/resume", json!({"threadId": c.thread}), WAIT);
}

/// The words of [`send`]'s refusal while Codex waits on a person: a line
/// would not answer the prompt, and the prompt is read and answered by id
/// ([`requests`], [`answer`]).
pub const ERR_WAITING: &str = "Codex is waiting on an approval or a question";

/// How a message reached the lane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sent {
    /// The lane was idle: a turn started.
    Started { turn: String },
    /// The lane was working: the text JOINED the running turn (`turn/steer`),
    /// as a line typed into Codex's terminal while it works does (0.174's
    /// "Messages to be submitted after next tool call"): Codex reads it at its
    /// next step. Not `codex queue`, which runs it as a new turn after this one
    /// ends and which an interrupt drops (both measured on 0.174.0).
    Steered { turn: String },
}

fn read_info(c: &mut Conn) -> Result<Info, String> {
    let t = c.rpc.call("thread/read", json!({"threadId": c.thread}), WAIT)?;
    info_from(&t["thread"]).ok_or_else(|| "the worker's thread could not be read".to_string())
}

fn text_input(text: &str) -> Value {
    json!([{"type": "text", "text": text, "text_elements": []}])
}

/// Send `text` to the lane of tmux session `session`. The caller has applied
/// `harness::typed_line_ok`; `model` and `effort` ride a turn this STARTS
/// (Codex keeps them for later turns, as the protocol says). A steered line
/// changes no model. Refused with [`ERR_WAITING`] while a prompt is up.
pub fn send(session: &str, text: &str, model: Option<&str>, effort: Option<&str>) -> Result<Sent, String> {
    let mut c = connect(session)?;
    // Twice at most: a turn that ends between the read and the steer makes the
    // steer fail on its `expectedTurnId`, and the next read sees it idle.
    for attempt in 0..2 {
        let info = read_info(&mut c)?;
        match info.status {
            // A thread whose last turn failed takes a new turn like an idle one
            // (the terminal accepts one too); the server answers if it cannot.
            Status::Idle | Status::SystemError => {
                let mut p = json!({"threadId": c.thread, "input": text_input(text)});
                if let Some(m) = model {
                    p["model"] = json!(m);
                }
                if let Some(e) = effort {
                    p["effort"] = json!(e);
                }
                let r = c.rpc.call("turn/start", p, WAIT)?;
                return Ok(Sent::Started { turn: r["turn"]["id"].as_str().unwrap_or_default().to_string() });
            }
            Status::Active { .. } if info.status.waiting().is_some() => return Err(ERR_WAITING.into()),
            Status::Active { .. } => {
                let Some(turn) = running_turn(&mut c)? else { continue };
                match c.rpc.call("turn/steer", json!({"threadId": c.thread, "expectedTurnId": turn, "input": text_input(text)}), WAIT) {
                    Ok(_) => return Ok(Sent::Steered { turn }),
                    Err(_) if attempt == 0 => continue,
                    Err(e) => return Err(format!("turn/steer: {e}")),
                }
            }
            Status::Other(o) => return Err(format!("the worker is in a state this build does not know ({o})")),
        }
    }
    Err("the worker's turn changed while sending; nothing was sent".into())
}

/// What [`interrupt`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interrupted {
    pub turn: String,
    /// The thread was seen to leave the turn within [`STOP_PROOF`].
    pub confirmed: bool,
    /// The turn was waiting on a prompt, which the interrupt cancels with it.
    pub was_waiting: bool,
}

/// How long [`interrupt`] watches for the turn to end.
const STOP_PROOF: Duration = Duration::from_secs(4);

/// Interrupt the running turn: `turn/interrupt`, the protocol's Esc. Refuses
/// when no turn runs (nothing to stop), presses nothing on a screen, and
/// proves the stop by the thread's own status.
pub fn interrupt(session: &str) -> Result<Interrupted, String> {
    let mut c = connect(session)?;
    let info = read_info(&mut c)?;
    if !matches!(info.status, Status::Active { .. }) {
        return Err(ERR_NOT_RUNNING.into());
    }
    let was_waiting = info.status.waiting().is_some();
    let Some(turn) = running_turn(&mut c)? else { return Err(ERR_NOT_RUNNING.into()) };
    c.rpc.call("turn/interrupt", json!({"threadId": c.thread, "turnId": turn}), WAIT)?;
    let end = std::time::Instant::now() + STOP_PROOF;
    let mut confirmed = false;
    while std::time::Instant::now() < end {
        if read_info(&mut c).is_ok_and(|i| !matches!(i.status, Status::Active { .. })) {
            confirmed = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    Ok(Interrupted { turn, confirmed, was_waiting })
}

/// [`interrupt`]'s refusal on a lane with no running turn.
pub const ERR_NOT_RUNNING: &str = "no turn is running";

/// A server request waiting for a person (an approval, a question), as a
/// connection that resumed the thread received it. Pending requests are
/// REPLAYED to every connection that calls `thread/resume`, under the same
/// id (measured on 0.174.0, `fixtures/codex-appserver/0.174.0/`), so a fresh
/// connection reads them and answers by id.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub id: Value,
    pub method: String,
    pub params: Value,
}

/// How long a resumed connection listens for replayed requests.
const REPLAY: Duration = Duration::from_millis(600);

fn pending_on(c: &mut Conn) -> Result<Vec<Request>, String> {
    c.rpc.call("thread/resume", json!({"threadId": c.thread, "excludeTurns": true}), WAIT)?;
    let _ = c.rpc.wait_for(REPLAY, |_| false);
    let events = c.rpc.take_events();
    let resolved: Vec<Value> = events
        .iter()
        .filter(|e| e["method"] == "serverRequest/resolved")
        .map(|e| e["params"]["requestId"].clone())
        .collect();
    Ok(events
        .into_iter()
        .filter(|e| e.get("id").is_some() && e["method"].is_string())
        .filter(|e| e["params"]["threadId"].as_str().is_none_or(|t| t == c.thread))
        .filter(|e| !resolved.contains(&e["id"]))
        .map(|e| Request { id: e["id"].clone(), method: e["method"].as_str().unwrap_or_default().to_string(), params: e["params"].clone() })
        .collect())
}

/// The lane's pending requests, oldest first. Empty unless the thread says it
/// waits on someone (the resume is only made then).
pub fn requests(session: &str) -> Result<Vec<Request>, String> {
    let mut c = connect(session)?;
    if read_info(&mut c)?.status.waiting().is_none() {
        return Ok(Vec::new());
    }
    pending_on(&mut c)
}

/// What [`answer`] saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answered {
    /// `serverRequest/resolved` for that id arrived after the answer.
    Resolved,
    /// The answer went, and no resolution was seen in time.
    Unconfirmed,
}

/// The words of [`answer`]'s refusal when the request it was asked about is
/// no longer pending: answered in the terminal, or by another client.
pub const ERR_GONE: &str = "the prompt changed";

/// Answer the pending request `which` picks with `result`, by its id, on a
/// fresh connection: the compare-and-swap of `agent_answer`. The request must
/// still be pending (replayed, and not resolved while this connection
/// listened), or [`ERR_GONE`]; then `serverRequest/resolved` for its id is the
/// proof. The terminal may answer in the gap between the read and this
/// answer; that residual is a few milliseconds wide and the server takes the
/// first answer only.
pub fn answer(session: &str, which: impl Fn(&Request) -> bool, result: Value) -> Result<Answered, String> {
    let mut c = connect(session)?;
    let pending = pending_on(&mut c)?;
    let req = pending.into_iter().find(|r| which(r)).ok_or(ERR_GONE)?;
    c.rpc.respond(&req.id, result)?;
    let id = req.id.clone();
    let seen = c.rpc.wait_for(Duration::from_secs(5), |e| e["method"] == "serverRequest/resolved" && e["params"]["requestId"] == id)?;
    Ok(if seen.is_some() { Answered::Resolved } else { Answered::Unconfirmed })
}

/// A request's choices, as the person sees them in the terminal: one per
/// entry of its own `availableDecisions` (a command approval) or its fixed
/// set (a file change), each with the decision that answers it and whether
/// it widens what the agent may do from now on. `None` for a request this
/// build cannot show whole (a question, permissions, an MCP form): those are
/// answered at the host.
pub fn choices(r: &Request) -> Option<Vec<Decision>> {
    let fixed = |list: &[&str]| -> Vec<Value> { list.iter().map(|d| json!(d)).collect() };
    let decisions: Vec<Value> = match r.method.as_str() {
        "item/commandExecution/requestApproval" => match r.params["availableDecisions"].as_array() {
            Some(a) if !a.is_empty() => a.clone(),
            _ => fixed(&["accept", "acceptForSession", "decline", "cancel"]),
        },
        "item/fileChange/requestApproval" => fixed(&["accept", "acceptForSession", "decline", "cancel"]),
        _ => return None,
    };
    // A plain "accept" can grant more than this one act: a file change with a
    // `grantRoot` asks for writes under it for the rest of the session, and a
    // managed-network prompt opens a host. Those, and any field this build
    // does not know (the protocol grew), make every accept the console's
    // alone (fail closed).
    let grants = lasting_grant(r);
    let out: Vec<Decision> = decisions
        .into_iter()
        .filter_map(|d| decision(&r.method, d))
        .map(|mut d| {
            if grants && d.result["decision"] == json!("accept") {
                d.widens = true;
            }
            d
        })
        .collect();
    (!out.is_empty()).then_some(out)
}

/// The fields of an approval request this build reads as description only
/// (0.174.0's schema, `schema-digest.json`). The `proposed…` amendments are
/// granted only by their own decisions, which are marked as widening.
const COMMAND_FIELDS: &[&str] = &[
    "approvalId", "command", "commandActions", "cwd", "environmentId", "itemId", "kind", "proposedExecpolicyAmendment",
    "proposedNetworkPolicyAmendments", "reason", "startedAtMs", "threadId", "turnId", "availableDecisions",
];
const FILE_FIELDS: &[&str] = &["itemId", "reason", "startedAtMs", "threadId", "turnId"];

/// Whether accepting `r` grants more than its one act.
fn lasting_grant(r: &Request) -> bool {
    let set = |k: &str| r.params.get(k).is_some_and(|v| !v.is_null());
    let known = if r.method.contains("fileChange") { FILE_FIELDS } else { COMMAND_FIELDS };
    let unknown = r.params.as_object().is_some_and(|o| o.iter().any(|(k, v)| !v.is_null() && !known.contains(&k.as_str())));
    unknown || set("networkApprovalContext") || set("grantRoot")
}

/// One of a request's choices.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    pub label: String,
    /// What answers it: `{decision: …}`.
    pub result: Value,
    /// It changes what the agent may do from now on (this session, or a rule).
    pub widens: bool,
}

fn decision(method: &str, d: Value) -> Option<Decision> {
    let what = if method.contains("fileChange") { "changes" } else { "commands" };
    let (label, widens) = match &d {
        Value::String(s) => match s.as_str() {
            "accept" => ("Yes, proceed".to_string(), false),
            "acceptForSession" => (format!("Yes, and don't ask again for these {what} this session"), true),
            "decline" => ("No, and let Codex continue without it".to_string(), false),
            // Codex's own words for it (0.174.0): the turn stops and waits for the next message.
            "cancel" => ("No, and tell Codex what to do differently".to_string(), false),
            // A decision this build does not know is not offered: the
            // terminal still has it.
            _ => return None,
        },
        Value::Object(o) => {
            if let Some(a) = o.get("acceptWithExecpolicyAmendment") {
                let words: Vec<&str> = a["execpolicy_amendment"].as_array().into_iter().flatten().filter_map(|w| w.as_str()).collect();
                (format!("Yes, and don't ask again for commands that start with `{}`", words.join(" ")), true)
            } else {
                return None;
            }
        }
        _ => return None,
    };
    Some(Decision { label, result: json!({"decision": d}), widens })
}

/// What a request shows the person, top to bottom: what it asks, the command
/// or the reason, and where.
pub fn lines(r: &Request) -> Vec<String> {
    let p = &r.params;
    let mut out = Vec::new();
    match r.method.as_str() {
        "item/commandExecution/requestApproval" => {
            out.push("Would you like to run the following command?".to_string());
            if let Some(reason) = p["reason"].as_str().filter(|s| !s.is_empty()) {
                out.push(format!("Reason: {reason}"));
            }
            let shown = p["commandActions"]
                .as_array()
                .map(|a| a.iter().filter_map(|x| x["command"].as_str()).collect::<Vec<_>>().join(" && "))
                .filter(|s| !s.is_empty())
                .or_else(|| p["command"].as_str().map(str::to_string))
                .unwrap_or_default();
            out.push(format!("$ {shown}"));
            if let Some(full) = p["command"].as_str().filter(|f| *f != shown) {
                out.push(format!("(runs as: {full})"));
            }
            if let Some(cwd) = p["cwd"].as_str() {
                out.push(format!("in {cwd}"));
            }
        }
        "item/fileChange/requestApproval" => {
            out.push("Would you like to make the following edits?".to_string());
            if let Some(reason) = p["reason"].as_str().filter(|s| !s.is_empty()) {
                out.push(format!("Reason: {reason}"));
            }
            if let Some(root) = p["grantRoot"].as_str() {
                out.push(format!("and to write under {root} for the rest of the session"));
            }
        }
        "item/tool/requestUserInput" => {
            for q in p["questions"].as_array().into_iter().flatten() {
                out.push(q["question"].as_str().unwrap_or_default().to_string());
            }
        }
        m => out.push(format!("Codex asks something this host does not read ({m})")),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_read_as_the_protocol_spells_them() {
        assert_eq!(status_of(&json!({"type": "idle"})), Status::Idle);
        let a = status_of(&json!({"type": "active", "activeFlags": ["waitingOnApproval"]}));
        assert_eq!(a.waiting(), Some("waiting on an approval"));
        assert_eq!(status_of(&json!({"type": "active", "activeFlags": []})).waiting(), None);
        assert_eq!(status_of(&json!({"type": "active", "activeFlags": ["waitingOnUserInput"]})).waiting(), Some("waiting on a question"));
        assert_eq!(status_of(&json!({"type": "active", "activeFlags": ["waitingOnSomethingNew"]})).waiting(), Some("waiting on you"));
        assert_eq!(status_of(&json!({"type": "systemError"})), Status::SystemError);
        assert_eq!(status_of(&json!({"type": "notLoaded"})), Status::Other("notLoaded".into()));
        assert_eq!(status_of(&json!(null)), Status::Other(String::new()));
    }

    fn replayed() -> Request {
        let v: Value = serde_json::from_str(include_str!("../tests/fixtures/codex-appserver/0.174.0/approval-replayed.json")).unwrap();
        Request { id: v["id"].clone(), method: v["method"].as_str().unwrap().to_string(), params: v["params"].clone() }
    }

    #[test]
    fn a_command_approval_offers_its_own_decisions_and_the_rule_is_the_hosts() {
        let r = replayed();
        let c = choices(&r).expect("a command approval is shown whole");
        assert_eq!(c.iter().map(|d| d.label.as_str()).collect::<Vec<_>>(), [
            "Yes, proceed",
            "Yes, and don't ask again for commands that start with `mkdir probe2`",
            "No, and tell Codex what to do differently",
        ]);
        assert_eq!(c.iter().map(|d| d.widens).collect::<Vec<_>>(), [false, true, false]);
        assert_eq!(c[0].result, json!({"decision": "accept"}));
        assert_eq!(c[1].result["decision"]["acceptWithExecpolicyAmendment"]["execpolicy_amendment"], json!(["mkdir", "probe2"]));
        assert_eq!(c[2].result, json!({"decision": "cancel"}));
        let l = lines(&r);
        assert_eq!(l[0], "Would you like to run the following command?");
        assert_eq!(l[1], "$ mkdir probe2");
        assert_eq!(l[2], "(runs as: /bin/zsh -lc 'mkdir probe2')");
        assert!(l[3].starts_with("in /") && l[3].ends_with("/.worktrees/lanea"), "{l:?}");
    }

    #[test]
    fn an_accept_that_grants_more_than_its_act_is_the_consoles() {
        let plain = Request { id: json!(1), method: "item/fileChange/requestApproval".into(), params: json!({"itemId": "i", "threadId": "t", "turnId": "u", "reason": null, "grantRoot": null}) };
        let widens = |r: &Request| choices(r).unwrap().into_iter().map(|d| (d.result["decision"].clone(), d.widens)).collect::<Vec<_>>();
        assert!(widens(&plain).contains(&(json!("accept"), false)), "one file change, nothing more");
        let root = Request { params: json!({"itemId": "i", "threadId": "t", "turnId": "u", "grantRoot": "/repo"}), ..plain.clone() };
        assert!(widens(&root).contains(&(json!("accept"), true)), "writes under a root for the session");
        let mut net = replayed();
        net.params["networkApprovalContext"] = json!({"host": "example.com"});
        assert!(widens(&net).contains(&(json!("accept"), true)), "a host opened");
        let mut grown = replayed();
        grown.params["somethingNew"] = json!(true);
        assert!(widens(&grown).contains(&(json!("accept"), true)), "a field this build does not know: fail closed");
        assert!(widens(&replayed()).contains(&(json!("accept"), false)), "the measured request: a plain accept");
    }

    #[test]
    fn an_unknown_decision_is_left_to_the_terminal_and_a_question_is_not_read() {
        let mut r = replayed();
        r.params["availableDecisions"] = json!(["accept", {"somethingNew": {}}, "decline"]);
        assert_eq!(choices(&r).unwrap().len(), 2);
        r.method = "item/tool/requestUserInput".into();
        assert_eq!(choices(&r), None);
        r.method = "item/fileChange/requestApproval".into();
        r.params = json!({"itemId": "i", "threadId": "t", "turnId": "u"});
        assert_eq!(choices(&r).unwrap().iter().filter(|d| d.widens).count(), 1, "only acceptForSession");
    }

    #[test]
    fn a_thread_answer_gives_the_model_and_effort() {
        let t = json!({"id": "t1", "status": {"type": "idle"}, "model": "gpt-6.2-sol", "reasoningEffort": "high"});
        assert_eq!(info_from(&t), Some(Info { thread: "t1".into(), status: Status::Idle, model: Some("gpt-6.2-sol".into()), effort: Some("high".into()) }));
        assert_eq!(info_from(&json!({})), None);
    }
}
