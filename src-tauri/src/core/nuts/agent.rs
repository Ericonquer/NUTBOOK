use std::{fs, io::{BufRead, BufReader, Write}, path::{Path, PathBuf}, process::{Command, Stdio}, sync::{atomic::{AtomicBool, Ordering}, Mutex, OnceLock}};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use super::{open, Result};

mod codex;
mod codex_images;
mod documents;
pub mod layout;
pub mod scheduler;
pub mod assist;
pub mod research;

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS nuts_agent_sessions(issue_id TEXT PRIMARY KEY,session_id TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS nuts_agent_workspaces(issue_id TEXT PRIMARY KEY,path TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS nuts_agent_runs(issue_id TEXT PRIMARY KEY,token TEXT NOT NULL,state TEXT NOT NULL,error TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS nuts_agent_bindings(issue_id TEXT NOT NULL,provider TEXT NOT NULL,session_id TEXT NOT NULL,workspace TEXT NOT NULL,PRIMARY KEY(issue_id,provider));
CREATE TABLE IF NOT EXISTS nuts_agent_preferences(issue_id TEXT PRIMARY KEY,provider TEXT NOT NULL CHECK(provider IN ('codex','workbuddy')));
CREATE TABLE IF NOT EXISTS nuts_codex_https_sessions(issue_id TEXT PRIMARY KEY,session_id TEXT NOT NULL,previous_session_id TEXT);
CREATE VIEW IF NOT EXISTS nuts_agent_preferred_provider AS
 SELECT issue_id,provider FROM nuts_agent_preferences
 UNION ALL
 SELECT s.issue_id,'workbuddy' FROM nuts_agent_sessions s JOIN nuts_agent_runs r ON r.issue_id=s.issue_id
 WHERE r.state='complete' AND NOT EXISTS(SELECT 1 FROM nuts_agent_preferences p WHERE p.issue_id=s.issue_id)
 AND NOT EXISTS(SELECT 1 FROM nuts_agent_bindings b WHERE b.issue_id=s.issue_id AND b.provider='codex')
 UNION ALL
 SELECT b.issue_id,'codex' FROM nuts_agent_bindings b JOIN nuts_agent_runs r ON r.issue_id=b.issue_id
 WHERE b.provider='codex' AND r.state='complete' AND NOT EXISTS(SELECT 1 FROM nuts_agent_preferences p WHERE p.issue_id=b.issue_id)
 AND NOT EXISTS(SELECT 1 FROM nuts_agent_sessions s WHERE s.issue_id=b.issue_id);";
struct Active { key: String, pid: Option<u32>, cancelled: bool, submitted: bool }
static STOPPING: AtomicBool = AtomicBool::new(false);
pub(crate) fn stopping() -> bool { STOPPING.load(Ordering::Acquire) }
fn is_catalog(key: &str) -> bool { key.starts_with("workbuddy-models:") }
fn busy() -> bool {
    active().lock().map_or(true, |slot| slot.as_ref().is_some_and(|task| !is_catalog(&task.key)))
}
static ACTIVE: OnceLock<Mutex<Option<Active>>> = OnceLock::new();
fn active() -> &'static Mutex<Option<Active>> { ACTIVE.get_or_init(|| Mutex::new(None)) }
struct Reservation { key: String }
impl Drop for Reservation {
    fn drop(&mut self) {
        if let Ok(mut slot) = active().lock() {
            if slot.as_ref().is_some_and(|task| task.key == self.key) { *slot = None; }
        }
    }
}
fn reserve(key: &str) -> Result<Reservation> {
    let mut slot = active().lock().map_err(|e| e.to_string())?;
    if stopping() { return Err("NUTBOOK_AGENT_STOPPING".into()); }
    if let Some(task) = slot.as_ref() {
        if !is_catalog(&task.key) || is_catalog(key) {
            return Err("An Agent is busy. Finish or cancel the current task first".into());
        }
        if let Some(pid) = task.pid { terminate(pid); }
    }
    *slot = Some(Active { key: key.into(), pid: None, cancelled: false, submitted: false });
    Ok(Reservation { key: key.into() })
}

#[derive(Serialize)]
pub struct Status { available: bool, connected: bool, active_issue: Option<String> }

#[derive(Deserialize, Serialize)]
pub struct ModelOption {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasoning_levels: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_reasoning_level: Option<String>,
}

fn runtime() -> Result<(PathBuf, PathBuf)> {
    if !cfg!(target_os = "macos") { return Err("WorkBuddy execution is currently available on macOS".into()); }
    let home = crate::core::cli::home_dir().map_err(|e| e.message)?;
    let bundle = [PathBuf::from("/Applications/WorkBuddy.app"), home.join("Applications/WorkBuddy.app")]
        .into_iter().find(|p| p.join("Contents/Resources/app.asar.unpacked/cli/dist/codebuddy-lite-wb.mjs").is_file())
        .ok_or("Install WorkBuddy before connecting it")?;
    let versions = home.join(".workbuddy/binaries/node/versions");
    let mut nodes: Vec<_> = fs::read_dir(versions).into_iter().flatten().flatten().map(|e| e.path().join("bin/node"))
        .filter(|p| p.is_file()).collect();
    nodes.sort(); nodes.reverse();
    nodes.extend([PathBuf::from("/opt/homebrew/opt/node@22/bin/node"), PathBuf::from("/opt/homebrew/bin/node"), PathBuf::from("/usr/local/bin/node")]);
    if let Some(path) = std::env::var_os("PATH") { nodes.extend(std::env::split_paths(&path).map(|p| p.join("node"))); }
    // WorkBuddy manages this runtime already. Never download a duplicate runtime.
    let node = nodes.into_iter().find(|p| Command::new(p).arg("--version").output().ok().is_some_and(|o| {
        o.status.success() && String::from_utf8_lossy(&o.stdout).trim_start_matches('v').split('.').next()
            .and_then(|v| v.parse::<u32>().ok()).is_some_and(|v| v >= 22)
    })).ok_or("Open WorkBuddy once to prepare its existing Node runtime")?;
    Ok((node, bundle.join("Contents/Resources/app.asar.unpacked/cli")))
}

fn root(dir: &Path) -> PathBuf { dir.join("nuts-agent").join("workbuddy") }

fn model_folder(dir: &Path, provider: &str) -> Result<PathBuf> {
    validate_provider(provider)?;
    Ok(if provider == "codex" { codex::root(dir) } else { root(dir) })
}

pub fn model(dir: &Path, provider: &str) -> Result<String> {
    match fs::read(model_folder(dir, provider)?.join("model.json")) {
        Ok(data) => serde_json::from_slice(&data).map_err(|error| error.to_string()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(error.to_string()),
    }
}

pub fn save_model(dir: &Path, provider: &str, value: &str) -> Result<String> {
    let folder = model_folder(dir, provider)?;
    let value = value.trim();
    let value = if provider == "workbuddy" && value == "auto" { "" } else { value };
    if value.len() > 128
        || (!value.is_empty() && !value.as_bytes()[0].is_ascii_alphanumeric())
        || !value.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'/'))
    {
        return Err("INVALID_NUTS_MODEL_ID".into());
    }
    private_dir(&folder)?;
    crate::core::html_edit::atomic_write_json(&folder.join("model.json"), &value)
        .map_err(|error| error.to_string())?;
    Ok(value.to_owned())
}

pub fn codex_reasoning(dir: &Path, model_id: &str, choice: Option<&str>) -> Result<String> {
    codex::reasoning(dir, model_id, choice)
}

pub fn models(dir: &Path, provider: &str) -> Result<Vec<ModelOption>> {
    validate_provider(provider)?;
    if provider == "codex" { return codex::models(); }
    let key = format!("workbuddy-models:{}", uuid::Uuid::new_v4());
    let _reservation = reserve(&key)?;
    let workspace = root(dir).join("connect");
    private_dir(&workspace)?;
    let mut models = Vec::new();
    bridge(dir, &key, json!({"mode":"models","workspace":workspace}), |event| {
        if event["type"] == "models" {
            models = serde_json::from_value(event["models"].clone()).map_err(|error| error.to_string())?;
        }
        Ok(())
    })?;
    Ok(models)
}

fn private_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path).map_err(|e| e.to_string())?;
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; fs::set_permissions(path, fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?; }
    Ok(())
}

fn session_workspace(dir: &Path, db: &rusqlite::Connection, id: &str, session: Option<&str>) -> Result<PathBuf> {
    let root = root(dir); private_dir(&root)?;
    let root = root.canonicalize().map_err(|e|e.to_string())?;
    let saved: Option<String> = db.query_row("SELECT path FROM nuts_agent_workspaces WHERE issue_id=?1",[id],|r|r.get(0)).optional().map_err(|e|e.to_string())?;
    let path = if let Some(saved) = saved { PathBuf::from(saved) }
    else if let Some(sid) = session {
        // Older builds changed cwd every round. Recover the most recent existing
        // transcript's real cwd once, then bind it permanently to the issue.
        uuid::Uuid::parse_str(sid).map_err(|_|"WorkBuddy session ID is invalid")?;
        let mut candidates = Vec::new();
        for entry in fs::read_dir(root.join("profile/projects")).into_iter().flatten().flatten() {
            let transcript = entry.path().join(format!("{sid}.jsonl"));
            let Ok(file) = fs::File::open(&transcript) else { continue; };
            let modified = file.metadata().and_then(|m|m.modified()).ok();
            for line in BufReader::new(std::io::Read::take(file,4 * 1024 * 1024)).lines().take(128).flatten() {
                let Ok(value) = serde_json::from_str::<Value>(&line) else { continue; };
                let Some(cwd) = value["cwd"].as_str() else { continue; };
                if let Ok(path) = Path::new(cwd).canonicalize() {
                    if path.is_dir() && path.starts_with(&root) { candidates.push((modified,path)); break; }
                }
            }
        }
        candidates.sort();
        candidates.pop().map(|(_,path)|path).ok_or("WORKBUDDY_SESSION_WORKSPACE_MISSING")?
    } else {
        let id = uuid::Uuid::parse_str(id).map_err(|_|"Invalid issue ID")?;
        root.join("workspaces").join(id.to_string())
    };
    if !path.starts_with(&root) { return Err("WorkBuddy workspace is outside the application directory".into()); }
    private_dir(&path)?;
    let path = path.canonicalize().map_err(|e|e.to_string())?;
    if !path.starts_with(&root) { return Err("WorkBuddy workspace is outside the application directory".into()); }
    db.execute("INSERT INTO nuts_agent_workspaces VALUES(?1,?2) ON CONFLICT(issue_id) DO UPDATE SET path=excluded.path",params![id,path.to_string_lossy()]).map_err(|e|e.to_string())?;
    Ok(path)
}

pub fn recover_interrupted(dir: &Path) -> Result<()> {
    let slot = active().lock().map_err(|e| e.to_string())?;
    let current = slot.as_ref().map(|a| a.key.clone());
    // An app crash must not leave its own issue claimed forever. The token guard
    // protects work subsequently claimed by an external agent.
    if current.is_none() {
        let db = open(dir)?;
        let stale: Vec<(String,String)> = {
            let mut q = db.prepare("SELECT issue_id,token FROM nuts_agent_runs WHERE state='running'").map_err(|e| e.to_string())?;
            let rows = q.query_map([], |r| Ok((r.get(0)?,r.get(1)?))).map_err(|e| e.to_string())?;
            rows.collect::<rusqlite::Result<_>>().map_err(|e| e.to_string())?
        };
        for (id,token) in stale { release(dir,&id,&token,"Interrupted. Retry this issue")?; }
    }
    Ok(())
}

pub fn status(dir: &Path) -> Result<Status> {
    recover_interrupted(dir)?;
    let current = active().lock().map_err(|e| e.to_string())?.as_ref()
        .filter(|task| !is_catalog(&task.key)).map(|task| task.key.clone());
    Ok(Status { available: runtime().is_ok(), connected: root(dir).join("connected").is_file() && !root(dir).join("disconnected").is_file(), active_issue: current })
}

fn validate_provider(provider: &str) -> Result<()> {
    if matches!(provider,"workbuddy"|"codex") { Ok(()) } else { Err("Unsupported execution Agent".into()) }
}
pub fn status_for(dir: &Path, provider: &str) -> Result<Status> {
    validate_provider(provider)?;
    if provider=="workbuddy" { return status(dir); }
    recover_interrupted(dir)?;
    let current = active().lock().map_err(|e| e.to_string())?.as_ref()
        .filter(|task| !is_catalog(&task.key)).map(|task| task.key.clone());
    Ok(codex::status(dir,current))
}
pub fn connect_to(dir: &Path, provider: &str, progress: impl FnMut(Value)) -> Result<()> {
    validate_provider(provider)?;
    if provider=="workbuddy" { return connect(dir,progress); }
    let _reservation=reserve("connect")?;
    codex::connect(dir)
}
pub fn disconnect_from(dir: &Path, provider: &str) -> Result<()> {
    validate_provider(provider)?;
    if provider=="workbuddy" { return disconnect(dir); }
    let _reservation=reserve("disconnect")?;
    private_dir(&codex::root(dir))?;
    fs::write(codex::root(dir).join("disconnected"), b"Nutbook dispatch disabled\n").map_err(|e|e.to_string())
}

fn terminate(pid: u32) {
    #[cfg(unix)] unsafe { libc::kill(-(pid as i32), libc::SIGTERM); }
    #[cfg(not(unix))] { let _ = Command::new("taskkill").args(["/PID",&pid.to_string(),"/T","/F"]).status(); }
}
fn register_child(pid: u32) -> Result<()> {
    register_child_for(pid, None)
}
fn register_child_for(pid: u32, key: Option<&str>) -> Result<()> {
    let mut slot=active().lock().map_err(|e|e.to_string())?;
    let task=slot.as_mut().filter(|task| key.map_or(true, |key| task.key == key))
        .ok_or("Agent task reservation disappeared")?;
    task.pid=Some(pid);
    if task.cancelled { return Err("Task cancelled".into()); }
    Ok(())
}
pub fn cancel(key: &str) -> Result<()> {
    let mut slot = active().lock().map_err(|e| e.to_string())?;
    let task = slot.as_mut().filter(|a| a.key == key).ok_or("This task is no longer running")?;
    if task.submitted { return Err("Agent result has already been returned".into()); }
    task.cancelled=true;
    if let Some(pid) = task.pid { terminate(pid); }
    Ok(())
}
fn submit_agent_file(dir: &Path, id: &str, token: &str, path: &Path, provider: &str) -> Result<i64> {
    // Serialize the last cancellation check with submission. A late cancellation
    // must neither submit a cancelled run nor report a committed result as cancelled.
    let mut slot=active().lock().map_err(|e|e.to_string())?;
    let task=slot.as_mut().filter(|t|t.key==id).ok_or("Agent task reservation disappeared")?;
    if task.cancelled { return Err("Task cancelled".into()); }
    let version=super::submit_file_from_agent(dir,id,token,path,provider)?;
    task.submitted=true;
    Ok(version)
}
pub fn shutdown() {
    STOPPING.store(true, Ordering::Release);
    if let Ok(mut slot) = active().lock() {
        if let Some(task) = slot.as_mut() {
            task.cancelled = true;
            if let Some(pid) = task.pid { terminate(pid); }
        }
    }
}

fn available_and_connected(dir: &Path, provider: &str) -> bool {
    if provider == "codex" {
        let status = codex::status(dir, None);
        status.available && status.connected
    } else {
        let root = root(dir);
        root.join("connected").is_file() && !root.join("disconnected").is_file() && runtime().is_ok()
    }
}

fn bridge(dir: &Path, key: &str, mut config: Value, mut event: impl FnMut(&Value) -> Result<()>) -> Result<()> {
    let (node, cli) = runtime()?;
    let root = root(dir); private_dir(&root)?;
    let script = root.join(if is_catalog(key) { "model-catalog.mjs" } else { "bridge.mjs" });
    fs::write(&script, include_str!("agent_bridge.mjs")).map_err(|e| e.to_string())?;
    config["module"] = json!(cli.join("dist/codebuddy-lite-wb.mjs"));
    config["product"] = json!(cli.join("product.json"));
    config["profile"] = json!(root.join("profile")); config["home"] = json!(root.join("home"));
    config["desktopHome"] = json!(crate::core::cli::home_dir().map_err(|error| error.message)?);
    let mut command = Command::new(node);
    command.arg(script).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(unix)] { use std::os::unix::process::CommandExt; unsafe { command.pre_exec(|| { if libc::setsid() < 0 { return Err(std::io::Error::last_os_error()); } Ok(()) }); } }
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let pid = child.id();
    if let Err(error)=register_child_for(pid, Some(key)) { terminate(pid); let _=child.wait(); return Err(error); }
    let result: Result<()> = (|| {
        let mut input = child.stdin.take().ok_or("WorkBuddy input unavailable")?;
        writeln!(input,"{}",config).map_err(|e| e.to_string())?; drop(input);
        let output = child.stdout.take().ok_or("WorkBuddy output unavailable")?;
        let mut finished = false;
        for line in BufReader::new(output).lines() {
            let value: Value = serde_json::from_str(&line.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            match value["type"].as_str() {
                Some("error") => return Err(value["message"].as_str().unwrap_or("WorkBuddy failed").to_string()),
                Some("connected" | "complete" | "models") => finished = true,
                _ => (),
            }
            event(&value)?;
        }
        if !finished { return Err("WorkBuddy stopped or the task was cancelled. You can retry".into()); }
        Ok(())
    })();
    terminate(pid); let _ = child.wait(); result
}

pub fn connect(dir: &Path, mut progress: impl FnMut(Value)) -> Result<()> {
    let _reservation = reserve("connect")?;
    let workspace = root(dir).join("connect"); private_dir(&workspace)?;
    bridge(dir,"connect",json!({"mode":"connect","workspace":workspace}), |value| { progress(value.clone()); Ok(()) })?;
    mark_connected(&root(dir))
}

fn mark_connected(root: &Path) -> Result<()> {
    let slot=active().lock().map_err(|e|e.to_string())?;
    if slot.as_ref().is_some_and(|task|task.cancelled) { return Err("Task cancelled".into()); }
    private_dir(root)?;
    fs::write(root.join("connected"), b"Agent login verified\n").map_err(|e|e.to_string())?;
    let disabled=root.join("disconnected");
    if disabled.exists() { fs::remove_file(disabled).map_err(|e|e.to_string())?; }
    Ok(())
}

/// Disable Nutbook dispatch, retaining the user's login, sessions and drafts.
pub fn disconnect(dir: &Path) -> Result<()> {
    let _reservation = reserve("disconnect")?;
    private_dir(&root(dir))?;
    fs::write(root(dir).join("disconnected"), b"Nutbook dispatch disabled\n").map_err(|e| e.to_string())
}

fn release(dir: &Path, id: &str, token: &str, error: &str) -> Result<()> {
    let mut db = open(dir)?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(|e| e.to_string())?;
    let changed = tx.execute("UPDATE issues SET status='open',token=NULL WHERE id=?1 AND token=?2 AND status='claimed'",params![id,token]).map_err(|e| e.to_string())?;
    if changed == 1 { super::enqueue_open(&tx,id)?; }
    tx.execute("UPDATE nuts_agent_runs SET state='failed',error=?3 WHERE issue_id=?1 AND token=?2",params![id,token,error]).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())
}

pub fn dispatch(dir: &Path, id: &str, progress: impl FnMut(Value)) -> Result<i64> { dispatch_to(dir,id,"workbuddy",progress) }

pub fn dispatch_to(dir: &Path, id: &str, provider: &str, progress: impl FnMut(Value)) -> Result<i64> {
    dispatch_inner(dir, id, provider, None, progress)?.ok_or_else(|| "Issue is no longer available".into())
}

fn dispatch_inner(dir: &Path, id: &str, provider: &str, schedule: Option<&scheduler::Candidate>, mut progress: impl FnMut(Value)) -> Result<Option<i64>> {
    validate_provider(provider)?;
    let _reservation = match reserve(id) {
        Ok(reservation) => reservation,
        Err(_) if schedule.is_some() => return Ok(None),
        Err(error) => return Err(error),
    };
    if schedule.is_some() && !available_and_connected(dir, provider) { return Ok(None); }
    if provider=="codex" && !codex::status(dir,None).connected { return Err("CODEX_LOGIN_REQUIRED".into()); }
    if provider=="workbuddy" && root(dir).join("disconnected").is_file() { return Err("WORKBUDDY_LOGIN_REQUIRED".into()); }
    let claim = {
        let mut db = open(dir)?;
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(|e| e.to_string())?;
        if let Some(candidate) = schedule {
            if !scheduler::begin(&tx, candidate)? { return Ok(None); }
        }
        let claim = super::claim_in(dir,&tx,id,None)?;
        // Persist a uniquely known legacy assignment before a new attempt replaces
        // its run state; a failed reassignment must keep that previous success.
        if let Some(previous)=claim.issue.agent_provider.as_deref() {
            tx.execute("INSERT OR IGNORE INTO nuts_agent_preferences VALUES(?1,?2)",params![id,previous]).map_err(|e|e.to_string())?;
        }
        tx.execute("INSERT INTO nuts_agent_runs(issue_id,token,state,error) VALUES(?1,?2,'running','') ON CONFLICT(issue_id) DO UPDATE SET token=excluded.token,state='running',error=''",params![id,claim.token]).map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        claim
    };
    let token = claim.token.clone();
    let result: Result<i64> = (|| {
        progress(json!({"type":"stage","stage":"preparing_attachments"}));
        let attachments = documents::prepare(dir, &claim)?;
        progress(json!({"type":"stage","stage":"claimed"}));
        if provider=="codex" {
            let version=codex::dispatch(dir,id,&token,&claim,&attachments,&mut progress)?;
            open(dir)?.execute("UPDATE nuts_agent_runs SET state='complete' WHERE issue_id=?1 AND token=?2",params![id,token]).map_err(|e|e.to_string())?;
            return Ok(version);
        }
        let db = open(dir)?;
        let session: Option<String> = db.query_row("SELECT session_id FROM nuts_agent_sessions WHERE issue_id=?1",[id],|r|r.get(0)).optional().map_err(|e| e.to_string())?;
        let workspace = session_workspace(dir,&db,id,session.as_deref())?;
        let round = workspace.join("rounds").join(uuid::Uuid::new_v4().to_string()); private_dir(&round)?;
        let context = round.join("context.json");
        let html = claim.task.output_format == super::settings::OutputFormat::Html;
        let output = round.join(if html { "draft.html" } else { "draft.md" });
        let mut snapshot = serde_json::to_value(&claim).map_err(|e|e.to_string())?;
        snapshot.as_object_mut().ok_or("Invalid claim")?.remove("token");
        snapshot["document_attachments"] = serde_json::to_value(&attachments).map_err(|error| error.to_string())?;
        if html { codex_images::html_inputs(&output, &mut snapshot)?; }
        fs::write(&context,serde_json::to_vec_pretty(&snapshot).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        let mut readable: Vec<_> = snapshot["library_references"].as_array().into_iter().flatten()
            .chain(snapshot["images"].as_array().into_iter().flatten())
            .filter_map(|r| r["path"].as_str().map(String::from)).collect();
        let card_ids: Vec<String> = {
            let mut query = db.prepare("SELECT id FROM board_cards WHERE issue_id=?1").map_err(|e|e.to_string())?;
            let rows = query.query_map([id],|r|r.get(0)).map_err(|e|e.to_string())?;
            rows.collect::<rusqlite::Result<_>>().map_err(|e|e.to_string())?
        };
        for card_id in card_ids {
            // Office attachments are supplied as extracted text. Only the
            // existing Markdown material paths still need direct Read access.
            if let Ok(path) = super::materials::markdown_path(dir,&claim.issue.board_id,&card_id,Some(id)) {
                readable.push(path.to_string_lossy().into_owned());
            }
        }
        let model = model(dir, provider)?;
        bridge(dir,id,json!({"mode":"dispatch","workspace":workspace,"context":context,"output":output,"readable":readable,"html":html,"revisionInstructions":if super::revisions::is_revision(dir,id)? { Some(super::revisions::INSTRUCTIONS) } else { None },"session_id":session,"model":model}), |value| {
            if let Some(sid) = value["session_id"].as_str() {
                db.execute("INSERT INTO nuts_agent_sessions VALUES(?1,?2) ON CONFLICT(issue_id) DO UPDATE SET session_id=excluded.session_id",params![id,sid]).map_err(|e|e.to_string())?;
            }
            progress(value.clone()); Ok(())
        })?;
        let metadata = fs::symlink_metadata(&output).map_err(|_|"WorkBuddy did not create a draft. Retry this issue")?;
        if !metadata.is_file() || metadata.file_type().is_symlink() { return Err("WorkBuddy output is not a regular draft file".into()); }
        let version = submit_agent_file(dir,id,&token,&output,"workbuddy")?;
        db.execute("UPDATE nuts_agent_runs SET state='complete' WHERE issue_id=?1 AND token=?2",params![id,token]).map_err(|e|e.to_string())?;
        Ok(version)
    })();
    if let Err(error) = &result { let _ = release(dir,id,&token,error); }
    if let Some(candidate) = schedule {
        scheduler::finish(&open(dir)?, candidate, result.as_ref().err().map(String::as_str))?;
    }
    result.map(Some)
}

#[cfg(test)]
fn serialize_agent_test() -> std::sync::MutexGuard<'static, ()> {
    static TEST_SLOT: Mutex<()> = Mutex::new(());
    TEST_SLOT.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn workspace_is_stable_and_legacy_transcripts_are_recovered() {
        let temp = tempfile::tempdir().unwrap(); let dir = temp.path(); let db = open(dir).unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        let path = session_workspace(dir,&db,&id,None).unwrap();
        assert_eq!(path,session_workspace(dir,&db,&id,Some(&uuid::Uuid::new_v4().to_string())).unwrap());
        let legacy_id = uuid::Uuid::new_v4().to_string(); let sid = uuid::Uuid::new_v4().to_string();
        let legacy = root(dir).join("runs/legacy"); private_dir(&legacy).unwrap();
        let project = root(dir).join("profile/projects/old-key"); private_dir(&project).unwrap();
        fs::write(project.join(format!("{sid}.jsonl")),format!("{}\n{}\n",json!({"type":"session-meta"}),json!({"cwd":legacy,"type":"message"}))).unwrap();
        assert_eq!(legacy.canonicalize().unwrap(), session_workspace(dir,&db,&legacy_id,Some(&sid)).unwrap());
        assert_eq!(legacy.canonicalize().unwrap(), session_workspace(dir,&db,&legacy_id,Some(&sid)).unwrap());
    }
    #[test] fn failed_reassignment_preserves_a_legacy_success() {
        let _test_slot = serialize_agent_test();
        let temp=tempfile::tempdir().unwrap(); let dir=temp.path();
        let id=super::super::create(dir,"Legacy","source.md","Source").unwrap();
        let first=super::super::claim(dir,&id,None).unwrap();
        super::super::submit(dir,&id,&first.token,"# Legacy result").unwrap();
        super::super::review::queue(dir,&id,1,&[super::super::review::Comment {target:None,start:None,end:None,quote:None,color:None,text:"Revise".into()}]).unwrap();
        let db=open(dir).unwrap();
        db.execute("INSERT INTO nuts_agent_sessions VALUES(?1,?2)",params![id,uuid::Uuid::new_v4().to_string()]).unwrap();
        db.execute("INSERT INTO nuts_agent_runs VALUES(?1,?2,'complete','')",params![id,first.token]).unwrap();
        let base=codex::root(dir); private_dir(&base.join("workspaces")).unwrap();
        fs::write(base.join("connected"),"verified").unwrap();
        fs::write(base.join("workspaces").join(&id),"not a directory").unwrap();
        // Fail before starting any executable or contacting a model.
        assert!(dispatch_to(dir,&id,"codex",|_|{}).is_err());
        let issue=super::super::list(dir).unwrap().remove(0);
        assert_eq!(issue.status,"open"); assert_eq!(issue.agent_provider.as_deref(),Some("workbuddy"));
        assert_eq!(db.query_row("SELECT provider FROM nuts_agent_preferences WHERE issue_id=?1",[id],|r|r.get::<_,String>(0)).unwrap(),"workbuddy");
    }
    #[test] fn cancellation_and_result_submission_are_serialized() {
        let _test_slot = serialize_agent_test();
        let temp=tempfile::tempdir().unwrap(); let dir=temp.path();
        let id=super::super::create(dir,"Test","source.md","Source").unwrap();
        let claim=super::super::claim(dir,&id,None).unwrap();
        let output=dir.join("result.md"); fs::write(&output,"# Result").unwrap();
        { let _reservation=reserve(&id).unwrap(); cancel(&id).unwrap(); assert!(submit_agent_file(dir,&id,&claim.token,&output,"workbuddy").is_err()); }
        assert!(super::super::drafts(dir,&id).unwrap().is_empty());
        { let _reservation=reserve(&id).unwrap(); assert_eq!(submit_agent_file(dir,&id,&claim.token,&output,"workbuddy").unwrap(),1); assert!(cancel(&id).unwrap_err().contains("already been returned")); }
        assert_eq!(super::super::list(dir).unwrap()[0].status,"review");
    }
    #[test] fn cancellation_before_process_start_is_retained() {
        let _test_slot = serialize_agent_test();
        let _reservation=reserve("early-cancel").unwrap();
        cancel("early-cancel").unwrap();
        assert_eq!(register_child(123).unwrap_err(),"Task cancelled");
        let temp=tempfile::tempdir().unwrap();
        assert!(mark_connected(temp.path()).is_err());
        assert!(!temp.path().join("connected").exists());
    }
    #[test]
    fn dispatch_preempts_catalog_without_releasing_the_new_reservation() {
        let _test_slot = serialize_agent_test();
        let catalog = reserve("workbuddy-models:initial").unwrap();
        assert!(!busy());
        let dispatch = reserve("issue").unwrap();
        assert!(register_child_for(123, Some(&catalog.key)).is_err());
        drop(catalog);
        assert!(busy());
        assert_eq!(active().lock().unwrap().as_ref().unwrap().key, "issue");
        assert!(reserve("workbuddy-models:later").is_err());
        drop(dispatch);
        assert!(!busy());
    }
    #[test] fn disconnect_blocks_new_dispatch_and_preserves_data() {
        let _test_slot = serialize_agent_test();
        let temp = tempfile::tempdir().unwrap(); let dir = temp.path();
        private_dir(&root(dir)).unwrap();
        fs::write(root(dir).join("connected"), "verified").unwrap();
        fs::write(root(dir).join("login-canary"), "keep").unwrap();
        let id = super::super::create(dir,"Test","source.md","Source").unwrap();
        disconnect(dir).unwrap();
        assert!(!status(dir).unwrap().connected);
        assert_eq!(dispatch(dir,&id, |_|{}).unwrap_err(), "WORKBUDDY_LOGIN_REQUIRED");
        assert_eq!(super::super::list(dir).unwrap()[0].status, "open");
        assert_eq!(fs::read_to_string(root(dir).join("login-canary")).unwrap(), "keep");
        let guard = reserve("busy").unwrap();
        assert!(disconnect(dir).is_err());
        drop(guard);
    }
    #[test] fn release_never_reopens_a_new_claim_or_submitted_draft() {
        let temp = tempfile::tempdir().unwrap(); let dir = temp.path();
        let id = super::super::create(dir,"Test","source.md","Source").unwrap();
        let claim = super::super::claim(dir,&id,None).unwrap();
        release(dir,&id,"stale","failed").unwrap();
        assert_eq!(super::super::list(dir).unwrap()[0].status,"claimed");
        release(dir,&id,&claim.token,"cancelled").unwrap();
        assert_eq!(super::super::list(dir).unwrap()[0].status,"open");
        let next = super::super::claim(dir,&id,None).unwrap();
        super::super::submit(dir,&id,&next.token,"Draft").unwrap();
        release(dir,&id,&next.token,"late error").unwrap();
        assert_eq!(super::super::list(dir).unwrap()[0].status,"review");
    }

    #[test] fn interrupted_runs_recover_without_stealing_external_claims() {
        let _test_slot = serialize_agent_test();
        let temp = tempfile::tempdir().unwrap(); let dir = temp.path();
        let id = super::super::create(dir,"Recovery","source.md","Source").unwrap();
        let old = super::super::claim(dir,&id,None).unwrap();
        open(dir).unwrap().execute("INSERT INTO nuts_agent_runs(issue_id,token,state) VALUES(?1,?2,'running')",params![id,old.token]).unwrap();
        status(dir).unwrap();
        assert_eq!(super::super::list(dir).unwrap()[0].status,"open");
        let external = super::super::claim(dir,&id,None).unwrap();
        open(dir).unwrap().execute("UPDATE nuts_agent_runs SET state='running' WHERE issue_id=?1",[&id]).unwrap();
        status(dir).unwrap();
        assert_eq!(super::super::list(dir).unwrap()[0].status,"claimed");
        super::super::submit(dir,&id,&external.token,"External draft").unwrap();
    }

    #[test]
    fn rejected_attachment_releases_issue_before_contacting_agent() {
        let _test_slot = serialize_agent_test();
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let id = super::super::create(dir, "Attachment retry", "source.md", "Fixture source").unwrap();
        let path = dir.join("Legacy: sample.doc");
        #[cfg(target_os = "windows")]
        let path = path.with_file_name("Legacy sample.doc");
        fs::write(&path, "Legacy fixture").unwrap();
        super::super::materials::import_for_issue(dir, "default", &id, &path).unwrap();
        assert_eq!(
            dispatch_to(dir, &id, "workbuddy", |_| {}).unwrap_err(),
            format!("NUTS_ATTACHMENT:format:{}", path.file_name().unwrap().to_str().unwrap())
        );
        assert_eq!(super::super::list(dir).unwrap()[0].status, "open");
        assert!(super::super::drafts(dir, &id).unwrap().is_empty());
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn live_document_attachment_contents() {
        let _test_slot = serialize_agent_test();
        let sample_dir = PathBuf::from(std::env::var_os("NUTBOOK_ATTACHMENT_SAMPLES").expect("Set download sample directory"));
        let profile = PathBuf::from(std::env::var_os("NUTBOOK_AGENT_TEST_PROFILE").expect("Set isolated WorkBuddy profile"));
        let samples = [
            ("Sample PDF.pdf", "moss-kite-4061"),
            ("Sample Word.docx", "kelp-tram-1937"),
            ("Sample Slides.pptx", "iris-pier-5728"),
            ("Sample Sheet.xlsx", "fern-depot-8642"),
        ];
        let mut failures = Vec::new();
        for provider in ["codex", "workbuddy"] {
            let temp = tempfile::tempdir().unwrap();
            let dir = temp.path();
            if provider == "workbuddy" {
                private_dir(&root(dir)).unwrap();
                for name in ["login-profile", "login-home"] {
                    let destination = name.trim_start_matches("login-");
                    std::os::unix::fs::symlink(profile.join(name), root(dir).join(destination)).unwrap();
                }
            }
            if let Err(error) = connect_to(dir, provider, |_| {}) {
                failures.push(format!("{provider} connection: {error}"));
                continue;
            }
            let id = super::super::create(dir, "Fictional attachment verification", "source.md",
                "Return a Markdown bullet per attached file, with its original filename and the exact fictional identifier from inside that file. Mark an unavailable content value as unreadable. Do not guess.").unwrap();
            for (name, _) in samples {
                super::super::materials::import_for_issue(dir, "default", &id, &sample_dir.join(name)).unwrap();
            }
            if let Err(error) = dispatch_to(dir, &id, provider, |_| {}) {
                failures.push(format!("{provider} dispatch: {error}"));
                continue;
            }
            let draft = super::super::drafts(dir, &id).unwrap().remove(0).markdown;
            for (name, expected) in samples {
                let matched = draft.lines().any(|line| line.contains(name) && line.contains(expected));
                eprintln!("{provider} {name}: {}", if matched { "matched" } else { "missing" });
                if !matched { failures.push(format!("{provider}: {name} content missing")); }
            }
            let saved = super::super::save_result(dir, &id, 1, None, |path| Ok(path.to_path_buf())).unwrap();
            assert_eq!(fs::read_to_string(saved).unwrap().trim(), draft.trim());
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    // Opt-in live dispatch with a public-only sample and an isolated WorkBuddy login.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn live_dispatch_with_web_research() {
        let _test_slot = serialize_agent_test();
        assert_eq!(std::env::var("NUTBOOK_CODEX_LIVE").as_deref(), Ok("1"));
        let profile = PathBuf::from(std::env::var_os("NUTBOOK_AGENT_TEST_PROFILE")
            .expect("Set the isolated WorkBuddy test profile"));
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let workbuddy = root(dir);
        private_dir(&workbuddy).unwrap();
        for name in ["profile", "home"] {
            std::os::unix::fs::symlink(profile.join(format!("login-{name}")), workbuddy.join(name)).unwrap();
        }
        connect_to(dir, "codex", |_| {}).unwrap();
        let board = super::super::board::create_board(dir, "网页检索验收", "research", "zh-CN").unwrap();
        let sample = include_str!("../../../../tests/fixtures/nuts/local-agent-web-research.md");
        for provider in ["codex", "workbuddy"] {
            let card = super::super::board::add(dir, &board, "IANA 验收样本", sample, "note", 0, 0).unwrap();
            let goal = sample.split_once("\n\n").unwrap().1.trim();
            let id = super::super::board::create_issue(dir, &board, "网页检索验收", &[card], None, goal).unwrap();
            super::super::board::open_issue(dir, &id).unwrap();
            assert_eq!(dispatch_to(dir, &id, provider, |_| {}).unwrap_or_else(|error| {
                panic!("{provider} dispatch failed: {error}")
            }), 1);
            let drafts = super::super::drafts(dir, &id).unwrap();
            assert!(
                ["iana.org/help/example-domains", "iana.org/domains/example", "iana.org/domains/reserved"]
                    .iter().any(|source| drafts[0].markdown.contains(source)),
                "{provider} returned no IANA source link"
            );
        }
    }

    // Explicit opt-in: uses the already authenticated temporary test profile,
    // and sends only the synthetic source below to the real WorkBuddy service.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn live_cancel_releases_own_claim() {
        let _test_slot = serialize_agent_test();
        let profile = std::env::var_os("NUTBOOK_AGENT_TEST_PROFILE").expect("Set the isolated test profile");
        let temp = tempfile::tempdir().unwrap(); let dir = temp.path(); let root = root(dir);
        private_dir(&root).unwrap();
        std::os::unix::fs::symlink(Path::new(&profile).join("login-profile"), root.join("profile")).unwrap();
        std::os::unix::fs::symlink(Path::new(&profile).join("login-home"), root.join("home")).unwrap();
        let id = super::super::create(dir,"取消验收","source.md","虚构验收资料：课末反馈卡。请据此写一句建议。").unwrap();
        let mut cancelled = false;
        let result = dispatch(dir,&id, |event| {
            if event["stage"] == "draft_written" && !cancelled { cancel(&id).unwrap(); cancelled = true; }
        });
        assert!(cancelled && result.is_err());
        assert_eq!(super::super::list(dir).unwrap()[0].status,"open");
        assert!(super::super::drafts(dir,&id).unwrap().is_empty());
        assert!(active().lock().unwrap().is_none());
        let sid: String = open(dir).unwrap().query_row("SELECT session_id FROM nuts_agent_sessions WHERE issue_id=?1",[&id],|r|r.get(0)).unwrap();
        let cwd: String = open(dir).unwrap().query_row("SELECT path FROM nuts_agent_workspaces WHERE issue_id=?1",[&id],|r|r.get(0)).unwrap();
        assert_eq!(dispatch(dir,&id, |_|{}).unwrap(),1);
        let after: (String,String) = open(dir).unwrap().query_row("SELECT session_id,path FROM nuts_agent_sessions JOIN nuts_agent_workspaces USING(issue_id) WHERE issue_id=?1",[&id],|r|Ok((r.get(0)?,r.get(1)?))).unwrap();
        assert_eq!(after,(sid,cwd));
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn live_dispatch_submits_and_revises_same_session() {
        let _test_slot = serialize_agent_test();
        let Some(profile) = std::env::var_os("NUTBOOK_AGENT_TEST_PROFILE") else { panic!("Set NUTBOOK_AGENT_TEST_PROFILE to the isolated test profile"); };
        let temp = tempfile::tempdir().unwrap(); let dir = temp.path(); let root = root(dir);
        private_dir(&root).unwrap();
        std::os::unix::fs::symlink(Path::new(&profile).join("login-profile"), root.join("profile")).unwrap();
        std::os::unix::fs::symlink(Path::new(&profile).join("login-home"), root.join("home")).unwrap();
        let configured_model = std::env::var("NUTBOOK_WORKBUDDY_LIVE_MODEL").ok();
        if let Some(selected) = configured_model.as_deref() {
            let catalog = models(dir, "workbuddy").unwrap();
            assert!(catalog.iter().any(|model| model.id == selected));
            assert!(catalog.iter().any(|model| model.id == "auto"));
            eprintln!("WorkBuddy catalog: {} entries", catalog.len());
            save_model(dir, "workbuddy", selected).unwrap();
        }
        let id = super::super::create(dir,"虚构课堂验收","source.md","虚构验收资料：课末学生写一个已理解概念和一个疑问。只据此写一段课堂反馈卡建议，不声称真实实验效果。").unwrap();
        assert_eq!(dispatch(dir,&id, |_|{}).unwrap(),1);
        let sid: String = open(dir).unwrap().query_row("SELECT session_id FROM nuts_agent_sessions WHERE issue_id=?1",[&id],|r|r.get(0)).unwrap();
        let cwd: String = open(dir).unwrap().query_row("SELECT path FROM nuts_agent_workspaces WHERE issue_id=?1",[&id],|r|r.get(0)).unwrap();
        assert!(!super::super::drafts(dir,&id).unwrap()[0].markdown.is_empty());
        assert!(dispatch(dir,&id, |_|{}).is_err()); // A review draft cannot be claimed again.
        super::super::review::queue(dir,&id,1,&[super::super::review::Comment {target:None,start:None,end:None,quote:None,color:None,text:"稿件第一行改为 # 验收修订版，仍明确资料是虚构样本。".into()}]).unwrap();
        if configured_model.is_some() {
            save_model(dir, "workbuddy", "").unwrap();
        }
        assert_eq!(dispatch(dir,&id, |_|{}).unwrap(),2);
        let next: String = open(dir).unwrap().query_row("SELECT session_id FROM nuts_agent_sessions WHERE issue_id=?1",[&id],|r|r.get(0)).unwrap();
        assert_eq!(sid,next);
        let transcript = fs::read_dir(root.join("profile/projects")).unwrap().flatten()
            .map(|entry|entry.path().join(format!("{sid}.jsonl"))).find(|p|p.is_file()).unwrap();
        let records: Vec<Value> = fs::read_to_string(transcript).unwrap().lines().filter_map(|l|serde_json::from_str(l).ok()).collect();
        assert!(records.iter().filter(|r|r["type"]=="message" && r["role"]=="user").count() >= 2,"Both user turns must exist in one transcript, not merely share an ID");
        if let Some(selected) = configured_model.as_deref() {
            let replies: Vec<_> = records.iter()
                .filter(|record| record["type"] == "message" && record["role"] == "assistant")
                .filter_map(|record| record["providerData"]["model"].as_str())
                .collect();
            eprintln!("WorkBuddy response models across both turns: {replies:?}");
            let expected = std::env::var("NUTBOOK_WORKBUDDY_LIVE_RESPONSE_MODEL")
                .unwrap_or_else(|_| selected.to_owned());
            assert_eq!(replies.first().copied(), Some(expected.as_str()));
            assert!(replies.len() >= 2);
        }
        let current_cwd: String = open(dir).unwrap().query_row("SELECT path FROM nuts_agent_workspaces WHERE issue_id=?1",[&id],|r|r.get(0)).unwrap();
        assert_eq!(cwd,current_cwd);
        let drafts = super::super::drafts(dir,&id).unwrap();
        assert_eq!(drafts.len(),2);
        assert!(drafts.iter().any(|d|d.version==2 && d.markdown.contains("验收修订版")));
    }
}
