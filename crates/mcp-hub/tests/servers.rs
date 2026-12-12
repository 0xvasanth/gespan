//! Real server processes behind a real endpoint. The fixture is this test
//! binary re-run as a line-delimited MCP server.
use mcp_hub::{Config, Grant, Hub, Observer, ServerSpec, Sharing, Spawned, Spawner, Token};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{BufRead, BufReader, Write},
    net::TcpStream,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

const FIXTURE: &str = "MCP_HUB_FIXTURE_SERVER";

/// Runs as the MCP server when the test binary is re-executed.
#[test]
fn fixture_server() {
    let Some(name) = std::env::var_os(FIXTURE) else {
        return;
    };
    let name = name.to_string_lossy().into_owned();
    let mut output = std::io::stdout();
    let mut send = |value: Value| {
        writeln!(output, "{value}").unwrap();
        output.flush().unwrap();
    };
    let mut version = 1;
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let id = message["id"].clone();
        let result = match message["method"].as_str().unwrap_or("") {
            "initialize" => json!({
                "protocolVersion":"2025-11-25",
                "capabilities":{"tools":{"listChanged":true},"prompts":{"listChanged":true},"resources":{"subscribe":true}},
                "serverInfo":{"name":name,"version":"1"},
            }),
            "tools/list" => {
                let mut tools = vec![
                    json!({"name":"who","inputSchema":{"type":"object"}}),
                    // Junk a broken server might list.
                    json!(5),
                    json!({"name":"no-schema"}),
                ];
                tools.extend(
                    (1..version).map(
                        |n| json!({"name":format!("extra{n}"),"inputSchema":{"type":"object"}}),
                    ),
                );
                json!({"tools":tools})
            }
            "resources/list" => json!({"resources":[{"uri":"file:///r","name":"r"}]}),
            "resources/subscribe" if message["params"]["uri"] == "file:///refused" => {
                send(
                    json!({"jsonrpc":"2.0","id":id,"error":{"code":-32602,"message":"No such resource"}}),
                );
                continue;
            }
            "resources/subscribe" | "resources/unsubscribe" => {
                send(
                    json!({"method":"notifications/message","params":{"level":"error","data":message["method"]}}),
                );
                json!({})
            }
            "resources/read" if message["params"]["uri"] == "file:///missing" => {
                send(
                    json!({"jsonrpc":"2.0","id":id,"error":{"code":-32002,"message":"Not found"}}),
                );
                continue;
            }
            "resources/read" => {
                if let Some(token) = message["params"]["_meta"].get("progressToken") {
                    send(
                        json!({"method":"notifications/progress","params":{"progressToken":token,"progress":1}}),
                    );
                    // The result mustn't overtake it.
                    std::thread::sleep(Duration::from_millis(100));
                }
                json!({"contents":[{"uri":message["params"]["uri"],"text":name}]})
            }
            "prompts/list" => json!({"prompts":[
                {"name":"greet"},
                {"name":"a".repeat(80)},
            ]}),
            "prompts/get" if message["params"]["name"] == "greet" => json!({
                "messages":[{"role":"user","content":{"type":"text","text":message["params"]["arguments"]["who"]}}],
            }),
            "prompts/get" => {
                send(
                    json!({"jsonrpc":"2.0","id":id,"error":{"code":-32602,"message":"No such prompt"}}),
                );
                continue;
            }
            "tools/call" => {
                let arguments = &message["params"]["arguments"];
                if arguments["crash"] == true {
                    std::process::exit(9);
                }
                if arguments["junk"] == true {
                    send(json!({"jsonrpc":"2.0","id":id,"result":5}));
                    continue;
                }
                if arguments["change"] == true {
                    version += 1;
                    send(json!({"method":"notifications/tools/list_changed"}));
                }
                if arguments["changePrompts"] == true {
                    send(json!({"method":"notifications/prompts/list_changed"}));
                }
                if arguments["log"] == true {
                    send(
                        json!({"method":"notifications/message","params":{"level":arguments["level"],"data":arguments["text"]}}),
                    );
                }
                if arguments["sample"] == true {
                    send(
                        json!({"id":"ask","method":"sampling/createMessage","params":{"maxTokens":1,"messages":[]}}),
                    );
                }
                if let Some(token) = message["params"]["_meta"].get("progressToken") {
                    send(
                        json!({"method":"notifications/progress","params":{"progressToken":token,"progress":1}}),
                    );
                }
                if let Some(wait) = arguments["waitMs"].as_u64() {
                    std::thread::sleep(Duration::from_millis(wait));
                }
                let text = json!({
                    "server":name,
                    "pid":std::process::id(),
                    "cwd":std::env::current_dir().unwrap(),
                    "echo":arguments["echo"],
                });
                json!({"content":[{"type":"text","text":text.to_string()}],"isError":false})
            }
            "ping" => json!({}),
            _ if id.is_null() => continue,
            _ => {
                send(json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"no"}}));
                continue;
            }
        };
        if !id.is_null() {
            send(json!({"jsonrpc":"2.0","id":id,"result":result}));
        }
    }
    std::process::exit(0);
}

/// Runs as a server that speaks only protocol 2026-07-28 when the test binary
/// is re-executed: it refuses `initialize`, wants who's asking on every
/// request, sends notifications only on a `subscriptions/listen` stream, and
/// asks for input by answering `input_required`. It turns down any resource
/// with `refused` in its URI, and keeps tool lists for `FIXTURE_TTL_MS`
/// (none by default) in `FIXTURE_SCOPE` (`private` by default).
#[test]
#[expect(clippy::too_many_lines, reason = "older than the limit")]
fn sessionless_fixture_server() {
    let Some(name) = std::env::var_os(FIXTURE) else {
        return;
    };
    let name = name.to_string_lossy().into_owned();
    let mut output = std::io::stdout();
    let mut send = |value: Value| {
        writeln!(output, "{value}").unwrap();
        output.flush().unwrap();
    };
    let mut version = 1;
    let ttl: u64 = std::env::var("FIXTURE_TTL_MS").map_or(0, |ttl| ttl.parse().unwrap());
    let scope = std::env::var("FIXTURE_SCOPE").unwrap_or_else(|_| "private".into());
    // The open stream and what it took.
    let mut listen: Option<(Value, Value)> = None;
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let id = message["id"].clone();
        let method = message["method"].as_str().unwrap_or("");
        let params = &message["params"];
        if id.is_null() {
            if method == "notifications/cancelled"
                && listen
                    .as_ref()
                    .is_some_and(|(open, _)| *open == params["requestId"])
            {
                listen = None;
            }
            continue;
        }
        let error = |code: i64, text: &str| json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":text,"data":{"supported":["2026-07-28"]}}});
        if method == "initialize" {
            send(error(-32022, "Only 2026-07-28 is spoken here"));
            continue;
        }
        let meta = &params["_meta"];
        if meta["io.modelcontextprotocol/protocolVersion"] != "2026-07-28"
            || !meta["io.modelcontextprotocol/clientCapabilities"].is_object()
        {
            send(error(-32602, "request _meta is missing who is asking"));
            continue;
        }
        let input_required = |requests: Value, state: &str| json!({"resultType":"input_required","inputRequests":requests,"requestState":state});
        let text = |value: Value| json!({"resultType":"complete","content":[{"type":"text","text":value.to_string()}],"isError":false});
        let result = match method {
            "server/discover" => json!({
                "resultType":"complete",
                "supportedVersions":["2026-07-28"],
                "capabilities":{"tools":{"listChanged":true},"resources":{"subscribe":true}},
                "ttlMs":0,
                "cacheScope":"private",
                "_meta":{"io.modelcontextprotocol/serverInfo":{"name":name,"version":"1"}},
            }),
            "subscriptions/listen" => {
                let mut wanted = params["notifications"].clone();
                if let Some(uris) = wanted["resourceSubscriptions"].as_array_mut() {
                    uris.retain(|uri| !uri.as_str().unwrap_or("").contains("refused"));
                }
                send(
                    json!({"jsonrpc":"2.0","method":"notifications/subscriptions/acknowledged","params":{
                        "_meta":{"io.modelcontextprotocol/subscriptionId":id},
                        "notifications":wanted,
                    }}),
                );
                listen = Some((id.clone(), wanted));
                // The stream stays open; it has no answer until it ends.
                continue;
            }
            "resources/subscribe" | "resources/unsubscribe" => {
                send(error(-32601, "subscriptions are a stream on this version"));
                continue;
            }
            "tools/list" => {
                let mut tools = vec![json!({"name":"who","inputSchema":{"type":"object"}})];
                tools.extend(
                    (1..version).map(
                        |n| json!({"name":format!("extra{n}"),"inputSchema":{"type":"object"}}),
                    ),
                );
                json!({"resultType":"complete","tools":tools,"ttlMs":ttl,"cacheScope":scope})
            }
            "resources/list" => {
                json!({"resultType":"complete","resources":[{"uri":"file:///r","name":"r"}]})
            }
            "tools/call" => {
                let arguments = &params["arguments"];
                let responses = &params["inputResponses"];
                let state = params["requestState"].as_str().unwrap_or("");
                if arguments["quietChange"] == true {
                    version += 1;
                }
                if arguments["change"] == true {
                    version += 1;
                    if let Some((open, wanted)) = &listen {
                        if wanted["toolsListChanged"] == true {
                            send(
                                json!({"jsonrpc":"2.0","method":"notifications/tools/list_changed","params":{
                                    "_meta":{"io.modelcontextprotocol/subscriptionId":open},
                                }}),
                            );
                        }
                    }
                }
                if arguments["roots"] == true {
                    if state != "roots" {
                        send(json!({"jsonrpc":"2.0","id":id,"result":input_required(
                            json!({"r":{"method":"roots/list","params":{}}}),
                            "roots",
                        )}));
                        continue;
                    }
                    send(json!({"jsonrpc":"2.0","id":id,"result":text(responses["r"].clone())}));
                    continue;
                }
                if arguments["elicit"] == true {
                    if state != "asked" {
                        let ask = json!({"method":"elicitation/create","params":{
                            "mode":"form",
                            "message":"Go ahead?",
                            "requestedSchema":{"type":"object","properties":{"ok":{"type":"boolean"}}},
                        }});
                        send(
                            json!({"jsonrpc":"2.0","id":id,"result":input_required(json!({"go":ask}),"asked")}),
                        );
                        continue;
                    }
                    send(json!({"jsonrpc":"2.0","id":id,"result":text(responses["go"].clone())}));
                    continue;
                }
                if arguments["forever"] == true {
                    send(
                        json!({"jsonrpc":"2.0","id":id,"result":{"resultType":"input_required","requestState":"again"}}),
                    );
                    continue;
                }
                text(json!({
                    "server":name,
                    "pid":std::process::id(),
                    "version":meta["io.modelcontextprotocol/protocolVersion"],
                    "capabilities":meta["io.modelcontextprotocol/clientCapabilities"],
                    "listening":listen.as_ref().map(|(_, wanted)| wanted.clone()),
                }))
            }
            _ => {
                send(error(-32601, "no"));
                continue;
            }
        };
        send(json!({"jsonrpc":"2.0","id":id,"result":result}));
    }
    std::process::exit(0);
}

#[derive(Default)]
struct Processes {
    started: AtomicUsize,
    children: Mutex<Vec<Arc<Mutex<Child>>>>,
}

impl Processes {
    /// Processes of the fixture still running.
    fn alive(&self) -> usize {
        self.children
            .lock()
            .unwrap()
            .iter()
            .filter(|child| matches!(child.lock().unwrap().try_wait(), Ok(None)))
            .count()
    }
}

impl Drop for Processes {
    fn drop(&mut self) {
        for child in self.children.lock().unwrap().iter() {
            let _ = child.lock().unwrap().kill();
        }
    }
}

struct Spawn(Arc<Processes>, Duration);

impl Spawner for Spawn {
    fn spawn(&self, spec: &ServerSpec, workspace: Option<&Path>) -> std::io::Result<Spawned> {
        std::thread::sleep(self.1);
        let mut command = Command::new(&spec.command);
        command
            .args(&spec.args)
            .envs(&spec.env)
            .env(FIXTURE, &spec.id)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(workspace) = workspace {
            command.current_dir(workspace);
        }
        let mut child = command.spawn()?;
        let (stdin, stdout) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
        let pid = child.id();
        let child = Arc::new(Mutex::new(child));
        self.0.started.fetch_add(1, Ordering::SeqCst);
        self.0.children.lock().unwrap().push(child.clone());
        Ok(Spawned {
            pid,
            stdin: Box::new(stdin),
            stdout: Box::new(stdout),
            stop: Box::new(move || {
                let mut child = child.lock().unwrap();
                let _ = child.kill();
                let _ = child.wait();
            }),
        })
    }
}

fn server(id: &str, sharing: Sharing) -> ServerSpec {
    ServerSpec {
        id: id.into(),
        command: std::env::current_exe().unwrap().to_string_lossy().into(),
        args: vec![
            "--exact".into(),
            "fixture_server".into(),
            "--nocapture".into(),
        ],
        env: BTreeMap::new(),
        sharing,
        tools: None,
    }
}

/// A server that speaks only protocol 2026-07-28.
fn sessionless(id: &str, sharing: Sharing) -> ServerSpec {
    let mut spec = server(id, sharing);
    spec.args[1] = "sessionless_fixture_server".into();
    spec
}

#[derive(Default)]
struct Notes {
    demoted: Mutex<Vec<String>>,
    listed: AtomicUsize,
}

struct Noting(Arc<Notes>);

impl Observer for Noting {
    fn demoted(&self, server: &str, _: &str) {
        self.0.demoted.lock().unwrap().push(server.to_owned());
    }
    fn listed(&self, _: &str, _: &[Value]) {
        self.0.listed.fetch_add(1, Ordering::SeqCst);
    }
}

struct Rig {
    hub: Hub,
    processes: Arc<Processes>,
    notes: Arc<Notes>,
}

fn rig(servers: Vec<ServerSpec>, tune: impl FnOnce(&mut Config)) -> Rig {
    let processes = Arc::new(Processes::default());
    let notes = Arc::new(Notes::default());
    let mut config = Config::new("test-hub", "1");
    config.spawner = Some(Arc::new(Spawn(processes.clone(), Duration::ZERO)));
    config.observer = Arc::new(Noting(notes.clone()));
    tune(&mut config);
    let hub = Hub::start(config).unwrap();
    hub.set_servers(servers);
    Rig {
        hub,
        processes,
        notes,
    }
}

fn grant(session: i64, workspace: &Path, servers: &[&str]) -> Grant {
    Grant {
        session,
        workspace: workspace.to_owned(),
        toolkits: BTreeSet::new(),
        servers: servers.iter().map(|id| (*id).to_owned()).collect(),
    }
}

/// An MCP client over plain HTTP.
struct Agent {
    authority: String,
    bearer: String,
    session: String,
}

fn exchange(agent: &Agent, session: Option<&str>, body: &str) -> (String, String) {
    let extra = session.map_or_else(String::new, |session| {
        format!("Mcp-Session-Id: {session}\r\nMCP-Protocol-Version: 2025-11-25\r\n")
    });
    send(agent, &extra, body)
}

fn exchange_as(agent: &Agent, version: &str, body: &str) -> (String, String) {
    let method = serde_json::from_str::<Value>(body).unwrap()["method"].clone();
    let extra = format!(
        "MCP-Protocol-Version: {version}\r\nMcp-Method: {}\r\nMcp-Name: docs__who\r\n",
        method.as_str().unwrap()
    );
    send(agent, &extra, body)
}

fn send(agent: &Agent, extra: &str, body: &str) -> (String, String) {
    let mut stream = TcpStream::connect(&agent.authority).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let mut request = format!(
        "POST /mcp HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nAuthorization: {}\r\nAccept: application/json, text/event-stream\r\nContent-Type: application/json\r\nContent-Length: {}\r\n",
        agent.authority,
        agent.bearer,
        body.len()
    );
    request += extra;
    stream
        .write_all(format!("{request}\r\n{body}").as_bytes())
        .unwrap();
    let mut response = String::new();
    let mut reader = BufReader::new(stream);
    while let Ok(read) = reader.read_line(&mut response) {
        if read == 0 || (response.contains("\"id\":") && response.ends_with("\n\n")) {
            break;
        }
    }
    let (headers, body) = response.split_once("\r\n\r\n").unwrap_or((&response, ""));
    (headers.to_lowercase(), body.to_owned())
}

fn reply_of(body: &str) -> Value {
    body.lines()
        .rev()
        .filter_map(|line| {
            serde_json::from_str::<Value>(line.strip_prefix("data:").unwrap_or(line).trim()).ok()
        })
        .find(|message| message.get("id").is_some())
        .unwrap_or_else(|| panic!("no reply in {body:?}"))
}

impl Agent {
    fn connect(hub: &Hub, token: &Token) -> Self {
        Self::connect_with(hub, token, json!({}))
    }

    /// An agent that says it can do `capabilities`.
    fn connect_with(hub: &Hub, token: &Token, capabilities: Value) -> Self {
        let authority = hub.url()["http://".len()..]
            .split('/')
            .next()
            .unwrap()
            .to_owned();
        let mut agent = Self {
            authority,
            bearer: token.bearer(),
            session: String::new(),
        };
        let init = json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":capabilities,"clientInfo":{"name":"t","version":"1"}}});
        let (headers, _) = exchange(&agent, None, &init.to_string());
        agent.session = headers
            .lines()
            .find_map(|line| line.strip_prefix("mcp-session-id: "))
            .unwrap()
            .trim()
            .to_owned();
        let session = agent.session.clone();
        exchange(
            &agent,
            Some(&session),
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        );
        agent
    }

    fn request(&self, method: &str, params: Value) -> Value {
        let body = json!({"jsonrpc":"2.0","id":2,"method":method,"params":params});
        reply_of(&exchange(self, Some(&self.session), &body.to_string()).1)
    }

    fn tools(&self) -> Vec<String> {
        let reply = self.request("tools/list", json!({}));
        let mut names: Vec<_> = reply["result"]["tools"]
            .as_array()
            .unwrap_or_else(|| panic!("{reply}"))
            .iter()
            .map(|tool| tool["name"].as_str().unwrap().to_owned())
            .collect();
        names.sort();
        names
    }

    fn call(&self, tool: &str, arguments: Value) -> Value {
        let reply = self.request("tools/call", json!({"name":tool,"arguments":arguments}));
        let text = reply["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_else(|| panic!("{reply}"));
        serde_json::from_str(text).unwrap_or_else(|_| json!({"error":text}))
    }
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// #186: 10 sessions across 10 worktrees using 3 shared servers need 3 server
/// processes and no process per session.
#[test]
fn ten_sessions_share_three_server_processes() {
    let folders: Vec<_> = (0..10).map(|_| tempfile::tempdir().unwrap()).collect();
    let rig = rig(
        ["docs", "search", "fetch"]
            .map(|id| server(id, Sharing::Shared))
            .to_vec(),
        |_| {},
    );
    let agents: Vec<_> = folders
        .iter()
        .enumerate()
        .map(|(n, folder)| {
            let token = rig.hub.mint(grant(
                n as i64 + 1,
                folder.path(),
                &["docs", "search", "fetch"],
            ));
            Agent::connect(&rig.hub, &token)
        })
        .collect();
    let mut pids = BTreeSet::new();
    std::thread::scope(|scope| {
        let calls: Vec<_> = agents
            .iter()
            .map(|agent| {
                scope.spawn(move || {
                    ["docs", "search", "fetch"].map(|id| {
                        agent.call(&format!("{id}__who"), json!({}))["pid"]
                            .as_u64()
                            .unwrap()
                    })
                })
            })
            .collect();
        for call in calls {
            pids.extend(call.join().unwrap());
        }
    });
    assert_eq!(pids.len(), 3, "{pids:?}");
    assert_eq!(rig.processes.started.load(Ordering::SeqCst), 3);
    assert_eq!(rig.processes.alive(), 3);
    let running = rig.hub.running();
    assert_eq!(running.len(), 3);
    assert!(running.iter().all(|process| process.sessions.len() == 10));
}

#[test]
fn a_workspace_server_runs_once_per_folder_in_that_folder() {
    let (first, second) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let rig = rig(vec![server("files", Sharing::PerWorkspace)], |_| {});
    let a = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, first.path(), &["files"])));
    let b = Agent::connect(&rig.hub, &rig.hub.mint(grant(2, first.path(), &["files"])));
    let c = Agent::connect(&rig.hub, &rig.hub.mint(grant(3, second.path(), &["files"])));
    let (a, b, c) = (
        a.call("files__who", json!({})),
        b.call("files__who", json!({})),
        c.call("files__who", json!({})),
    );
    assert_eq!(a["pid"], b["pid"]);
    assert_ne!(a["pid"], c["pid"]);
    let folder = |reply: &Value| {
        PathBuf::from(reply["cwd"].as_str().unwrap())
            .canonicalize()
            .unwrap()
    };
    assert_eq!(folder(&a), first.path().canonicalize().unwrap());
    assert_eq!(folder(&c), second.path().canonicalize().unwrap());
}

#[test]
fn a_per_session_server_runs_once_per_session_and_ends_with_it() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![server("browser", Sharing::PerSession)], |_| {});
    let a = Agent::connect(
        &rig.hub,
        &rig.hub.mint(grant(1, folder.path(), &["browser"])),
    );
    let b = Agent::connect(
        &rig.hub,
        &rig.hub.mint(grant(2, folder.path(), &["browser"])),
    );
    assert_ne!(
        a.call("browser__who", json!({}))["pid"],
        b.call("browser__who", json!({}))["pid"]
    );
    assert_eq!(rig.processes.alive(), 2);
    rig.hub.revoke(1);
    wait_until("the session's server to stop", || {
        rig.processes.alive() == 1
    });
}

#[test]
fn listing_is_served_from_the_cache_and_starts_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let mut docs = server("docs", Sharing::Shared);
    docs.tools = Some(vec![json!({"name":"who","inputSchema":{"type":"object"}})]);
    let rig = rig(vec![docs], |_| {});
    let agent = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["docs"])));
    assert_eq!(agent.tools(), ["docs__who"]);
    assert_eq!(rig.processes.started.load(Ordering::SeqCst), 0, "lazy");
    agent.call("docs__who", json!({}));
    assert_eq!(rig.processes.started.load(Ordering::SeqCst), 1);
}

#[test]
fn a_server_that_answers_junk_fails_that_call_and_nothing_else() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![server("docs", Sharing::Shared)], |_| {});
    let agent = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["docs"])));
    assert_eq!(agent.tools(), ["docs__who"], "junk list items are left out");
    let failed = agent.request(
        "tools/call",
        json!({"name":"docs__who","arguments":{"junk":true}}),
    );
    assert!(!failed["error"].is_null(), "{failed}");
    assert_eq!(
        agent.call("docs__who", json!({"echo":"fine"}))["echo"],
        "fine"
    );
}

/// Kiro negotiates 2026-07-28, which requires this; old servers never send it.
#[test]
fn a_result_from_an_older_server_is_marked_complete_for_newer_agents() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![server("docs", Sharing::Shared)], |_| {});
    let agent = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["docs"])));
    agent.tools();
    let body = json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{
        "name":"docs__who",
        "arguments":{},
        "_meta":{
            "io.modelcontextprotocol/protocolVersion":"2026-07-28",
            "io.modelcontextprotocol/clientInfo":{"name":"t","version":"1"},
            "io.modelcontextprotocol/clientCapabilities":{},
        },
    }});
    let (_, reply) = exchange_as(&agent, "2026-07-28", &body.to_string());
    let reply = reply_of(&reply);
    assert_eq!(reply["result"]["resultType"], "complete", "{reply}");
}

#[test]
fn a_session_sees_only_the_servers_it_was_granted() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(
        vec![
            server("mine", Sharing::Shared),
            server("other", Sharing::Shared),
        ],
        |_| {},
    );
    let agent = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["mine"])));
    assert_eq!(agent.tools(), ["mine__who"]);
    let refused = agent.request("tools/call", json!({"name":"other__who","arguments":{}}));
    assert_eq!(refused["result"]["isError"], true, "{refused}");
    assert_eq!(
        rig.processes.started.load(Ordering::SeqCst),
        1,
        "only mine ran"
    );
}

#[test]
fn concurrent_calls_get_their_own_answers() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![server("docs", Sharing::Shared)], |_| {});
    let agents: Vec<_> = (1..=4)
        .map(|n| Agent::connect(&rig.hub, &rig.hub.mint(grant(n, folder.path(), &["docs"]))))
        .collect();
    std::thread::scope(|scope| {
        for (n, agent) in agents.iter().enumerate() {
            scope.spawn(move || {
                for call in 0..5 {
                    let echo = format!("{n}-{call}");
                    // Every agent uses the same JSON-RPC id.
                    let reply = agent.call("docs__who", json!({"echo":echo}));
                    assert_eq!(reply["echo"], echo);
                }
            });
        }
    });
}

#[test]
fn an_idle_server_stops_and_comes_back_on_the_next_call() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![server("docs", Sharing::Shared)], |config| {
        config.server_idle = Duration::from_millis(150);
    });
    let agent = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["docs"])));
    assert_eq!(agent.tools(), ["docs__who"]);
    let first = agent.call("docs__who", json!({}))["pid"].clone();
    wait_until("the idle server to stop", || rig.processes.alive() == 0);
    assert_eq!(
        agent.tools(),
        ["docs__who"],
        "the cache outlives the process"
    );
    assert_eq!(rig.processes.alive(), 0);
    assert_ne!(agent.call("docs__who", json!({}))["pid"], first);
}

#[test]
fn a_busy_server_is_not_stopped_as_idle() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![server("docs", Sharing::Shared)], |config| {
        config.server_idle = Duration::from_millis(50);
    });
    let agent = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["docs"])));
    let reply = agent.call("docs__who", json!({"waitMs":400,"echo":"finished"}));
    assert_eq!(reply["echo"], "finished");
}

#[test]
fn the_cap_stops_the_longest_idle_server_first() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(
        ["a", "b", "c"]
            .map(|id| server(id, Sharing::Shared))
            .to_vec(),
        |config| config.max_servers = 2,
    );
    let agent = Agent::connect(
        &rig.hub,
        &rig.hub.mint(grant(1, folder.path(), &["a", "b", "c"])),
    );
    agent.call("a__who", json!({}));
    std::thread::sleep(Duration::from_millis(30));
    agent.call("b__who", json!({}));
    agent.call("c__who", json!({}));
    let running: Vec<_> = rig.hub.running().iter().map(|p| p.server.clone()).collect();
    assert_eq!(running, ["b", "c"]);
    wait_until("a to stop", || rig.processes.alive() == 2);
}

#[test]
fn a_server_that_crashes_fails_the_call_and_restarts_on_the_next() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![server("docs", Sharing::Shared)], |_| {});
    let agent = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["docs"])));
    let first = agent.call("docs__who", json!({}))["pid"].clone();
    let failed = agent.request(
        "tools/call",
        json!({"name":"docs__who","arguments":{"crash":true}}),
    );
    assert_eq!(failed["result"]["isError"], true, "{failed}");
    assert_eq!(
        failed["result"]["content"][0]["text"],
        "The MCP server stopped"
    );
    wait_until("the crash to be noted", || rig.hub.running().is_empty());
    assert_ne!(agent.call("docs__who", json!({}))["pid"], first);
    assert!(rig.hub.errors().iter().any(|error| error.server == "docs"));
}

/// Reads the server-to-agent stream until `seen` or the timeout.
fn stream_has(agent: &Agent, seen: &str, wait: Duration, act: impl FnOnce()) -> bool {
    let mut stream = TcpStream::connect(&agent.authority).unwrap();
    stream.set_read_timeout(Some(wait)).unwrap();
    write!(
        stream,
        "GET /mcp HTTP/1.1\r\nHost: {}\r\nAuthorization: {}\r\nMcp-Session-Id: {}\r\nMCP-Protocol-Version: 2025-11-25\r\nAccept: text/event-stream\r\n\r\n",
        agent.authority, agent.bearer, agent.session
    )
    .unwrap();
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    assert!(line.contains(" 200 "), "{line}");
    act();
    let deadline = Instant::now() + wait;
    while Instant::now() < deadline {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => return false,
            Ok(_) if line.contains(seen) => return true,
            Ok(_) => {}
        }
    }
    false
}

#[test]
fn a_changed_tool_list_reaches_every_agent_using_that_server_after_the_cache_refreshes() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(
        vec![
            server("docs", Sharing::Shared),
            server("other", Sharing::Shared),
        ],
        |_| {},
    );
    let a = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["docs"])));
    let b = Agent::connect(&rig.hub, &rig.hub.mint(grant(2, folder.path(), &["docs"])));
    let bystander = Agent::connect(&rig.hub, &rig.hub.mint(grant(3, folder.path(), &["other"])));
    assert_eq!(b.tools(), ["docs__who"]);
    bystander.tools();
    std::thread::scope(|scope| {
        let waiting_b =
            scope.spawn(|| stream_has(&b, "tools/list_changed", Duration::from_secs(5), || {}));
        let waiting_bystander = scope.spawn(|| {
            stream_has(
                &bystander,
                "tools/list_changed",
                Duration::from_millis(1500),
                || {},
            )
        });
        std::thread::sleep(Duration::from_millis(200));
        a.call("docs__who", json!({"change":true}));
        assert!(waiting_b.join().unwrap(), "the other user was told");
        assert!(!waiting_bystander.join().unwrap(), "a non-user was not");
    });
    assert_eq!(
        b.tools(),
        ["docs__extra1", "docs__who"],
        "the cache was refreshed"
    );
}

#[test]
fn a_shared_server_that_asks_for_sampling_is_refused_and_moves_to_one_per_session() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![server("docs", Sharing::Shared)], |_| {});
    let a = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["docs"])));
    let b = Agent::connect(&rig.hub, &rig.hub.mint(grant(2, folder.path(), &["docs"])));
    a.call("docs__who", json!({"sample":true}));
    wait_until("the server to be demoted", || {
        !rig.notes.demoted.lock().unwrap().is_empty()
    });
    assert_eq!(*rig.notes.demoted.lock().unwrap(), ["docs"]);
    assert_ne!(
        a.call("docs__who", json!({}))["pid"],
        b.call("docs__who", json!({}))["pid"]
    );
}

#[test]
fn a_server_question_goes_to_the_one_agent_it_can_belong_to() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![server("mine", Sharing::PerSession)], |_| {});
    let a = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["mine"])));
    let call = json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{
        "name":"mine__who","arguments":{"sample":true,"waitMs":100},
    }});
    let (_, body) = exchange(&a, Some(&a.session), &call.to_string());
    assert!(body.contains("sampling/createMessage"), "{body}");
}

#[test]
fn a_demoted_process_stops_once_its_calls_finish() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![server("docs", Sharing::Shared)], |config| {
        config.server_idle = Duration::from_millis(400);
    });
    let a = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["docs"])));
    a.call("docs__who", json!({"sample":true}));
    wait_until("the server to be demoted", || {
        !rig.notes.demoted.lock().unwrap().is_empty()
    });
    assert!(rig.hub.running().is_empty(), "it's off the books at once");
    wait_until("the demoted process to stop", || rig.processes.alive() == 0);
}

#[test]
fn a_session_that_loses_a_server_lets_go_of_it() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(
        vec![
            server("docs", Sharing::Shared),
            server("mine", Sharing::PerSession),
        ],
        |_| {},
    );
    let a = Agent::connect(
        &rig.hub,
        &rig.hub.mint(grant(1, folder.path(), &["docs", "mine"])),
    );
    let b = Agent::connect(&rig.hub, &rig.hub.mint(grant(2, folder.path(), &["docs"])));
    a.call("docs__who", json!({}));
    a.call("mine__who", json!({}));
    b.call("docs__who", json!({}));
    assert_eq!(rig.processes.alive(), 2);
    assert!(rig.hub.update(1, BTreeSet::new(), BTreeSet::new()));
    wait_until("its own process to stop", || rig.processes.alive() == 1);
    let running = rig.hub.running();
    assert_eq!(running[0].sessions, BTreeSet::from([2]), "{running:?}");
}

#[test]
fn logs_reach_a_lone_user_at_its_level_and_nobody_on_a_shared_process() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![server("docs", Sharing::Shared)], |_| {});
    let a = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["docs"])));
    let heard = |agent: &Agent, level: &str, text: &str, sender: &Agent| {
        stream_has(agent, text, Duration::from_millis(800), || {
            sender.call("docs__who", json!({"log":true,"level":level,"text":text}));
        })
    };
    assert!(
        heard(&a, "warning", "first", &a),
        "warnings and up by default"
    );
    assert!(!heard(&a, "info", "second", &a), "below the default");
    a.request("logging/setLevel", json!({"level":"debug"}));
    assert!(heard(&a, "info", "third", &a), "it asked for more");
    let b = Agent::connect(&rig.hub, &rig.hub.mint(grant(2, folder.path(), &["docs"])));
    b.call("docs__who", json!({}));
    assert!(
        !heard(&b, "error", "fourth", &a),
        "this may be about someone else's work"
    );
}

#[test]
fn a_subscription_the_server_refuses_fails_for_the_agent() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![server("docs", Sharing::Shared)], |_| {});
    let a = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["docs"])));
    let refused = a.request(
        "resources/subscribe",
        json!({"uri":"hub+docs:file:///refused"}),
    );
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .contains("No such resource"),
        "{refused}"
    );
    assert!(
        rig.hub.running()[0].idle.is_some(),
        "nothing holds the process open"
    );
}

#[test]
fn prompts_and_resources_go_through_to_their_server() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![server("docs", Sharing::Shared)], |_| {});
    let a = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["docs"])));
    let listed = a.request("prompts/list", json!({}));
    let names: Vec<_> = listed["result"]["prompts"]
        .as_array()
        .unwrap_or_else(|| panic!("{listed}"))
        .iter()
        .map(|prompt| prompt["name"].as_str().unwrap().to_owned())
        .collect();
    let long = format!("docs__{}", "a".repeat(80));
    assert_eq!(
        names,
        ["docs__greet".to_owned(), long],
        "tool limits don't apply"
    );
    let got = a.request(
        "prompts/get",
        json!({"name":"docs__greet","arguments":{"who":"Ada"}}),
    );
    assert_eq!(
        got["result"]["messages"][0]["content"]["text"], "Ada",
        "{got}"
    );
    let refused = a.request("prompts/get", json!({"name":"docs__nope"}));
    assert_eq!(refused["error"]["message"], "No such prompt", "{refused}");
    let unknown = a.request("prompts/get", json!({"name":"plain"}));
    assert!(!unknown["error"].is_null());
    let read = a.request("resources/read", json!({"uri":"hub+docs:file:///r"}));
    assert_eq!(read["result"]["contents"][0]["text"], "docs", "{read}");
    assert_eq!(read["result"]["contents"][0]["uri"], "file:///r");
    let missing = a.request("resources/read", json!({"uri":"hub+docs:file:///missing"}));
    assert_eq!(missing["error"]["message"], "Not found", "{missing}");
}

#[test]
fn reading_a_resource_keeps_its_progress_token() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![server("docs", Sharing::Shared)], |_| {});
    let a = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["docs"])));
    let read = json!({"jsonrpc":"2.0","id":2,"method":"resources/read","params":{
        "uri":"hub+docs:file:///r","_meta":{"progressToken":"mine"},
    }});
    let (_, body) = exchange(&a, Some(&a.session), &read.to_string());
    assert!(
        body.contains("notifications/progress") && body.contains("\"mine\""),
        "{body}"
    );
}

#[test]
fn a_tool_call_keeps_its_progress_token() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![server("docs", Sharing::Shared)], |_| {});
    let a = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["docs"])));
    let call = json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{
        "name":"docs__who","arguments":{"waitMs":100},"_meta":{"progressToken":"mine"},
    }});
    let (_, body) = exchange(&a, Some(&a.session), &call.to_string());
    assert!(
        body.contains("notifications/progress") && body.contains("\"mine\""),
        "{body}"
    );
}

#[test]
fn a_prompt_change_is_announced_as_one() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![server("docs", Sharing::Shared)], |_| {});
    let a = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["docs"])));
    a.request("prompts/list", json!({}));
    assert!(stream_has(
        &a,
        "prompts/list_changed",
        Duration::from_secs(5),
        || {
            a.call("docs__who", json!({"changePrompts":true}));
        }
    ));
}

#[test]
fn a_change_of_servers_tells_an_agent_to_read_every_list_again() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![server("docs", Sharing::Shared)], |_| {});
    let a = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &[])));
    let mut stream = TcpStream::connect(&a.authority).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();
    write!(
        stream,
        "GET /mcp HTTP/1.1\r\nHost: {}\r\nAuthorization: {}\r\nMcp-Session-Id: {}\r\nMCP-Protocol-Version: 2025-11-25\r\nAccept: text/event-stream\r\n\r\n",
        a.authority, a.bearer, a.session
    )
    .unwrap();
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    assert!(line.contains(" 200 "), "{line}");
    // The session starts hearing changes on its own task after `initialized`,
    // so a single change can come too early. Keep changing until it's heard.
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut servers = BTreeSet::from(["docs".to_owned()]);
    let mut waiting = vec!["tools", "prompts", "resources"];
    while !waiting.is_empty() {
        assert!(Instant::now() < deadline, "never told about {waiting:?}");
        assert!(rig.hub.update(1, BTreeSet::new(), servers.clone()));
        servers = if servers.is_empty() {
            BTreeSet::from(["docs".to_owned()])
        } else {
            BTreeSet::new()
        };
        line.clear();
        if reader.read_line(&mut line).is_ok() {
            waiting.retain(|list| !line.contains(&format!("{list}/list_changed")));
        }
    }
}

#[test]
fn a_session_gone_quiet_gives_up_its_servers_when_its_credential_expires() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![server("mine", Sharing::PerSession)], |config| {
        config.idle = Duration::from_millis(300);
        // Far past the credential, and the sweep runs a quarter of this.
        config.server_idle = Duration::from_secs(8);
    });
    let a = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["mine"])));
    let called = Instant::now();
    a.call("mine__who", json!({}));
    assert_eq!(rig.processes.alive(), 1);
    wait_until("its process to stop", || rig.processes.alive() == 0);
    assert!(called.elapsed() < Duration::from_secs(6), "not idled out");
}

#[test]
fn a_new_sharing_class_stops_the_process_of_the_old_one() {
    let folder = tempfile::tempdir().unwrap();
    let docs = server("docs", Sharing::Shared);
    let rig = rig(vec![docs.clone()], |_| {});
    let agent = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["docs"])));
    let before = agent.call("docs__who", json!({}))["pid"].clone();
    rig.hub
        .set_servers(vec![server("docs", Sharing::PerSession)]);
    wait_until("the old process to stop", || rig.processes.alive() == 0);
    assert_ne!(agent.call("docs__who", json!({}))["pid"], before);
    assert_eq!(rig.processes.alive(), 1);
}

#[test]
fn a_restart_leaves_no_process_that_was_starting_before_it() {
    let folder = tempfile::tempdir().unwrap();
    let processes = Arc::new(Processes::default());
    let mut config = Config::new("test-hub", "1");
    config.spawner = Some(Arc::new(Spawn(
        processes.clone(),
        Duration::from_millis(300),
    )));
    let hub = Hub::start(config).unwrap();
    hub.set_servers(vec![server("docs", Sharing::Shared)]);
    let a = Agent::connect(&hub, &hub.mint(grant(1, folder.path(), &["docs"])));
    std::thread::scope(|scope| {
        let call = scope.spawn(|| a.call("docs__who", json!({})));
        std::thread::sleep(Duration::from_millis(100));
        hub.restart("docs");
        assert!(call.join().unwrap()["error"]
            .as_str()
            .unwrap()
            .contains("changed"));
    });
    assert!(hub.running().is_empty());
    wait_until("the late process to stop", || {
        processes.started.load(Ordering::SeqCst) == 1 && processes.alive() == 0
    });
}

#[test]
fn a_server_removed_while_starting_leaves_no_process() {
    let folder = tempfile::tempdir().unwrap();
    let processes = Arc::new(Processes::default());
    let mut config = Config::new("test-hub", "1");
    config.spawner = Some(Arc::new(Spawn(
        processes.clone(),
        Duration::from_millis(300),
    )));
    let hub = Hub::start(config).unwrap();
    hub.set_servers(vec![server("docs", Sharing::Shared)]);
    let a = Agent::connect(&hub, &hub.mint(grant(1, folder.path(), &["docs"])));
    std::thread::scope(|scope| {
        let call = scope.spawn(|| a.call("docs__who", json!({})));
        std::thread::sleep(Duration::from_millis(100));
        hub.set_servers(Vec::new());
        assert!(call.join().unwrap()["error"]
            .as_str()
            .unwrap()
            .contains("changed"));
    });
    assert!(hub.running().is_empty());
    wait_until("the late process to stop", || {
        processes.started.load(Ordering::SeqCst) == 1 && processes.alive() == 0
    });
}

#[test]
fn subscriptions_reach_the_server_once_end_to_end() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![server("docs", Sharing::Shared)], |_| {});
    let a = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["docs"])));
    let b = Agent::connect(&rig.hub, &rig.hub.mint(grant(2, folder.path(), &["docs"])));
    let listed = a.request("resources/list", json!({}));
    let uri = listed["result"]["resources"][0]["uri"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(uri, "hub+docs:file:///r");
    assert!(a.request("resources/subscribe", json!({"uri":uri}))["error"].is_null());
    assert!(b.request("resources/subscribe", json!({"uri":uri}))["error"].is_null());
    let bad = a.request("resources/read", json!({"uri":"hub+nope:file:///r"}));
    assert!(!bad["error"].is_null());
    // A subscriber holds the process open past its idle time.
    assert!(rig.hub.running()[0].idle.is_none());
}

#[test]
fn changing_a_server_stops_its_old_process() {
    let folder = tempfile::tempdir().unwrap();
    let docs = server("docs", Sharing::Shared);
    let rig = rig(vec![docs.clone()], |_| {});
    let agent = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["docs"])));
    agent.call("docs__who", json!({}));
    assert_eq!(rig.processes.alive(), 1);
    let mut changed = docs;
    changed.env.insert("TOKEN".into(), "new".into());
    rig.hub.set_servers(vec![changed]);
    wait_until("the old process to stop", || rig.processes.alive() == 0);
}

#[test]
fn stopping_the_hub_stops_every_server() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![server("docs", Sharing::Shared)], |_| {});
    let Rig { hub, processes, .. } = rig;
    let agent = Agent::connect(&hub, &hub.mint(grant(1, folder.path(), &["docs"])));
    agent.call("docs__who", json!({}));
    assert_eq!(processes.alive(), 1);
    drop(hub);
    assert_eq!(processes.alive(), 0);
}

#[test]
fn a_server_that_speaks_only_the_sessionless_protocol_starts_and_answers() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![sessionless("new", Sharing::Shared)], |_| {});
    let agent = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["new"])));
    assert_eq!(agent.tools(), ["new__who"]);
    let answer = agent.call("new__who", json!({}));
    assert_eq!(answer["server"], "new");
    assert_eq!(answer["version"], "2026-07-28", "it was told who's asking");
    assert!(rig.hub.errors().is_empty(), "{:?}", rig.hub.errors());
}

#[test]
fn old_and_new_servers_run_side_by_side_for_one_agent() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(
        vec![
            server("old", Sharing::Shared),
            sessionless("new", Sharing::Shared),
        ],
        |_| {},
    );
    let agent = Agent::connect(
        &rig.hub,
        &rig.hub.mint(grant(1, folder.path(), &["old", "new"])),
    );
    assert_eq!(agent.call("old__who", json!({}))["server"], "old");
    assert_eq!(agent.call("new__who", json!({}))["server"], "new");
}

#[test]
fn a_sessionless_server_gets_its_folder_from_the_hub_when_it_asks_for_roots() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![sessionless("files", Sharing::PerWorkspace)], |_| {});
    let agent = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["files"])));
    let roots = agent.call("files__who", json!({"roots":true}));
    let uri = roots["roots"][0]["uri"]
        .as_str()
        .unwrap_or_else(|| panic!("{roots}"));
    assert!(uri.starts_with("file://"), "{uri}");
    let name = folder.path().file_name().unwrap().to_string_lossy();
    assert!(uri.contains(&*name), "{uri} is the session's folder");
}

/// The call an input belongs to is known on this protocol, so even a shared
/// process can ask the one agent that made it, and isn't moved for asking.
#[test]
fn a_shared_sessionless_servers_question_goes_to_the_agent_of_that_call() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![sessionless("new", Sharing::Shared)], |_| {});
    let a = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["new"])));
    let _b = Agent::connect(&rig.hub, &rig.hub.mint(grant(2, folder.path(), &["new"])));
    let call = json!({"jsonrpc":"2.0","id":7,"method":"tools/call","params":{
        "name":"new__who","arguments":{"elicit":true},
    }});
    let mut stream = TcpStream::connect(&a.authority).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let body = call.to_string();
    write!(
        stream,
        "POST /mcp HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nAuthorization: {}\r\nAccept: application/json, text/event-stream\r\nContent-Type: application/json\r\nContent-Length: {}\r\nMcp-Session-Id: {}\r\nMCP-Protocol-Version: 2025-11-25\r\n\r\n{body}",
        a.authority, a.bearer, body.len(), a.session
    )
    .unwrap();
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    let answer = loop {
        line.clear();
        assert!(reader.read_line(&mut line).unwrap() > 0, "the stream ended");
        let Some(message) = line
            .strip_prefix("data:")
            .and_then(|data| serde_json::from_str::<Value>(data.trim()).ok())
        else {
            continue;
        };
        if message["method"] == "elicitation/create" {
            assert_eq!(message["params"]["message"], "Go ahead?");
            let reply = json!({"jsonrpc":"2.0","id":message["id"],"result":{"action":"accept","content":{"ok":true}}});
            exchange(&a, Some(&a.session), &reply.to_string());
        } else if message["id"] == 7 {
            break message;
        }
    };
    let text = answer["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("{answer}"));
    let given: Value = serde_json::from_str(text).unwrap();
    assert_eq!(given["action"], "accept");
    assert_eq!(given["content"]["ok"], true);
    assert!(rig.notes.demoted.lock().unwrap().is_empty());
}

#[test]
fn a_sessionless_server_that_never_stops_asking_fails_that_call_only() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![sessionless("new", Sharing::Shared)], |_| {});
    let agent = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["new"])));
    let reply = agent.request(
        "tools/call",
        json!({"name":"new__who","arguments":{"forever":true}}),
    );
    let failure = reply.to_string();
    assert!(failure.contains("kept asking"), "{failure}");
    assert_eq!(agent.call("new__who", json!({}))["server"], "new");
}

#[test]
fn a_sessionless_servers_tool_change_reaches_other_agents_through_its_stream() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![sessionless("new", Sharing::Shared)], |_| {});
    let a = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["new"])));
    let b = Agent::connect(&rig.hub, &rig.hub.mint(grant(2, folder.path(), &["new"])));
    let listening = a.call("new__who", json!({}))["listening"].clone();
    assert_eq!(listening["toolsListChanged"], true, "{listening}");
    std::thread::scope(|scope| {
        let waiting =
            scope.spawn(|| stream_has(&b, "tools/list_changed", Duration::from_secs(5), || {}));
        std::thread::sleep(Duration::from_millis(200));
        a.call("new__who", json!({"change":true}));
        assert!(waiting.join().unwrap(), "the other user was told");
    });
    assert_eq!(b.tools(), ["new__extra1", "new__who"]);
}

#[test]
fn a_sessionless_server_hears_of_subscriptions_on_its_stream() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![sessionless("new", Sharing::Shared)], |_| {});
    let a = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["new"])));
    let b = Agent::connect(&rig.hub, &rig.hub.mint(grant(2, folder.path(), &["new"])));
    let uri = "hub+new:file:///r";
    assert!(a.request("resources/subscribe", json!({"uri":uri}))["error"].is_null());
    assert!(b.request("resources/subscribe", json!({"uri":uri}))["error"].is_null());
    let listening = a.call("new__who", json!({}))["listening"].clone();
    assert_eq!(listening["resourceSubscriptions"], json!(["file:///r"]));
    assert_eq!(listening["toolsListChanged"], true);
    a.request("resources/unsubscribe", json!({"uri":uri}));
    let listening = a.call("new__who", json!({}))["listening"].clone();
    assert_eq!(
        listening["resourceSubscriptions"],
        json!(["file:///r"]),
        "b holds it"
    );
    b.request("resources/unsubscribe", json!({"uri":uri}));
    let listening = a.call("new__who", json!({}))["listening"].clone();
    assert!(listening["resourceSubscriptions"].is_null(), "{listening}");
    assert_eq!(
        listening["toolsListChanged"], true,
        "the stream is still open"
    );
}

/// A client that shares one connection between its conversations names the
/// one calling in `_meta`; a bound credential serves that one only.
#[test]
fn a_bound_credential_serves_only_calls_from_its_own_caller() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![server("docs", Sharing::Shared)], |_| {});
    let token = rig.hub.mint(grant(1, folder.path(), &["docs"]));
    let agent = Agent::connect(&rig.hub, &token);
    let call = |conversation: Option<&str>| {
        let mut params = json!({"name":"docs__who","arguments":{}});
        if let Some(conversation) = conversation {
            params["_meta"] = json!({"client.example/conversation":conversation});
        }
        agent.request("tools/call", params)
    };
    assert!(
        call(None)["error"].is_null(),
        "an unbound credential serves anyone"
    );
    assert!(rig
        .hub
        .bind(1, "client.example/conversation", json!("mine")));
    assert!(call(Some("mine"))["error"].is_null());
    for other in [Some("theirs"), None] {
        let refused = call(other);
        assert_eq!(
            refused["error"]["message"], "This tool credential belongs to another conversation",
            "{refused}"
        );
    }
    // Whatever reaches the server is held to it, not just tool calls.
    let theirs = json!({"client.example/conversation":"theirs"});
    for (method, params) in [
        (
            "prompts/get",
            json!({"name":"docs__greet","arguments":{"who":"x"},"_meta":theirs}),
        ),
        (
            "resources/read",
            json!({"uri":"hub+docs:file:///r","_meta":theirs}),
        ),
        (
            "resources/subscribe",
            json!({"uri":"hub+docs:file:///r","_meta":theirs}),
        ),
    ] {
        let refused = agent.request(method, params);
        assert_eq!(
            refused["error"]["message"], "This tool credential belongs to another conversation",
            "{method}: {refused}"
        );
    }
    let mine = json!({"client.example/conversation":"mine"});
    let read = agent.request(
        "resources/read",
        json!({"uri":"hub+docs:file:///r","_meta":mine}),
    );
    assert!(read["error"].is_null(), "{read}");
    // A client that shares its connections lists for all of them at once.
    assert_eq!(agent.tools(), ["docs__who"]);
    let fresh = rig.hub.mint(grant(1, folder.path(), &["docs"]));
    let agent = Agent::connect(&rig.hub, &fresh);
    let reply = agent.request("tools/call", json!({"name":"docs__who","arguments":{}}));
    assert!(
        reply["error"].is_null(),
        "a new credential starts unbound: {reply}"
    );
    assert!(!rig.hub.bind(99, "client.example/conversation", json!("x")));
}

/// A credential minted bound never serves another caller, not even before
/// its client first uses it, and withdrawing it ends it for everyone.
#[test]
fn a_credential_minted_bound_serves_only_its_caller_until_withdrawn() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![server("docs", Sharing::Shared)], |_| {});
    let key = "client.example/conversation";
    let token = rig
        .hub
        .mint_bound(grant(1, folder.path(), &["docs"]), key, json!("mine"));
    let agent = Agent::connect(&rig.hub, &token);
    let call = |conversation: Option<&str>| {
        let mut params = json!({"name":"docs__who","arguments":{}});
        if let Some(conversation) = conversation {
            params["_meta"] = json!({key:conversation});
        }
        agent.request("tools/call", params)
    };
    for other in [None, Some("theirs")] {
        let refused = call(other);
        assert_eq!(
            refused["error"]["message"], "This tool credential belongs to another conversation",
            "{refused}"
        );
    }
    assert!(call(Some("mine"))["error"].is_null());
    let newer = rig.hub.mint(grant(1, folder.path(), &["docs"]));
    assert!(
        !rig.hub.withdraw(1, &token),
        "a replaced credential is already gone"
    );
    assert!(rig.hub.holds(1, &newer), "and its successor is left alone");
    assert!(rig.hub.withdraw(1, &newer));
    assert!(!rig.hub.has_grant(1));
}

/// On this protocol a subscription is taken or turned down in the stream's
/// acknowledgement, and one turned down fails like a refused subscribe.
#[test]
fn a_subscription_a_sessionless_server_turns_down_fails_for_the_agent() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![sessionless("new", Sharing::Shared)], |_| {});
    let a = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["new"])));
    let refused = a.request(
        "resources/subscribe",
        json!({"uri":"hub+new:file:///refused"}),
    );
    let message = refused["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("turned down"), "{refused}");
    assert!(message.contains("file:///refused"), "{refused}");
    assert!(
        rig.hub.running()[0].idle.is_some(),
        "nothing holds the process open"
    );
    let taken = a.request("resources/subscribe", json!({"uri":"hub+new:file:///r"}));
    assert!(taken["error"].is_null(), "{taken}");
    let listening = a.call("new__who", json!({}))["listening"].clone();
    assert_eq!(
        listening["resourceSubscriptions"],
        json!(["file:///r"]),
        "the one turned down is asked for no more"
    );
    assert!(rig.hub.running()[0].idle.is_none());
}

/// A list the server says to keep a while is served from the cache until
/// then, and asked for again after.
#[test]
fn a_list_is_asked_for_again_once_the_server_says_it_is_out_of_date() {
    let folder = tempfile::tempdir().unwrap();
    let mut new = sessionless("new", Sharing::Shared);
    new.env.insert("FIXTURE_TTL_MS".into(), "400".into());
    let rig = rig(vec![new], |_| {});
    let a = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["new"])));
    assert_eq!(a.tools(), ["new__who"]);
    // Changed without a word, so only the list's age can tell.
    a.call("new__who", json!({"quietChange":true}));
    assert_eq!(a.tools(), ["new__who"], "still fresh");
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(a.tools(), ["new__extra1", "new__who"]);
}

#[test]
fn a_list_out_of_date_starts_nothing_that_isnt_running() {
    let folder = tempfile::tempdir().unwrap();
    let mut new = sessionless("new", Sharing::Shared);
    new.env.insert("FIXTURE_TTL_MS".into(), "50".into());
    let rig = rig(vec![new], |config| {
        config.server_idle = Duration::from_millis(150);
    });
    let a = Agent::connect(&rig.hub, &rig.hub.mint(grant(1, folder.path(), &["new"])));
    assert_eq!(a.tools(), ["new__who"]);
    wait_until("the idle server to stop", || rig.processes.alive() == 0);
    assert_eq!(a.tools(), ["new__who"], "the stale list is all there is");
    assert_eq!(rig.processes.started.load(Ordering::SeqCst), 1);
    assert_eq!(rig.processes.alive(), 0);
}

/// The host keeps tool lists past a run, and so past a sign-in: a list the
/// server marks private is never handed to it.
#[test]
fn a_private_list_never_outlives_its_sign_in() {
    let folder = tempfile::tempdir().unwrap();
    let mut public = sessionless("public", Sharing::Shared);
    public.env.insert("FIXTURE_SCOPE".into(), "public".into());
    let rig = rig(
        vec![sessionless("private", Sharing::Shared), public],
        |_| {},
    );
    let a = Agent::connect(
        &rig.hub,
        &rig.hub
            .mint(grant(1, folder.path(), &["private", "public"])),
    );
    assert_eq!(a.tools(), ["private__who", "public__who"]);
    assert_eq!(rig.notes.listed.load(Ordering::SeqCst), 1, "the public one");
    rig.hub.restart("private");
    assert_eq!(a.tools(), ["private__who", "public__who"]);
    assert_eq!(
        rig.processes.started.load(Ordering::SeqCst),
        3,
        "after a sign-in the private list is asked for again"
    );
}

/// Each request says who's asking, so it says what that agent can do.
#[test]
fn a_sessionless_server_hears_what_each_agent_can_do() {
    let folder = tempfile::tempdir().unwrap();
    let rig = rig(vec![sessionless("new", Sharing::Shared)], |_| {});
    let asks = Agent::connect_with(
        &rig.hub,
        &rig.hub.mint(grant(1, folder.path(), &["new"])),
        json!({"elicitation":{},"sampling":{}}),
    );
    let plain = Agent::connect(&rig.hub, &rig.hub.mint(grant(2, folder.path(), &["new"])));
    let told = asks.call("new__who", json!({}))["capabilities"].clone();
    assert!(told["elicitation"].is_object(), "{told}");
    assert!(told["sampling"].is_object(), "{told}");
    let told = plain.call("new__who", json!({}))["capabilities"].clone();
    assert_eq!(told, json!({}), "nothing the other agent can do");
    assert_eq!(
        asks.call("new__who", json!({}))["pid"],
        plain.call("new__who", json!({}))["pid"],
        "one process for both"
    );
}
