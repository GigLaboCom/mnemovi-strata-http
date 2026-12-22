//! What is Strata's own, over HTTP with a fake engine: the pack's files,
//! every prompt sent as ids, and pictures read by a program beside the
//! engine. The server itself is tested where it lives, in mnemovi-basalt-http.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use base64::prelude::{Engine as _, BASE64_STANDARD};
use reqwest::{Client, StatusCode};
use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{json, Value};

/// Long enough for any machine: it ends a test that hangs, and times nothing.
const PATIENCE: Duration = Duration::from_secs(60);
const TEMPLATE: &str =
    "<|im_start|> <|im_end|> Reasoning effort is set to  reasoning_effort 'off' '<think>' '</think>'";

struct Server {
    child: Child,
    base: String,
    dir: PathBuf,
    client: Client,
}

impl Server {
    async fn ready(name: &str, tokenizer: Option<&Path>) -> Server {
        Server::start(name, tokenizer, false).await
    }

    /// With `reader`, the fake as `strata-vision` beside the fake engine.
    async fn start(name: &str, tokenizer: Option<&Path>, reader: bool) -> Server {
        let dir = scratch(name);
        let mut child = command(&dir, tokenizer, reader).spawn().unwrap();
        let mut log = BufReader::new(child.stderr.take().unwrap());
        let base = loop {
            let mut line = String::new();
            assert_ne!(log.read_line(&mut line).unwrap(), 0, "the server ended before it listened");
            if let Some((_, address)) = line.split_once("listening on ") {
                break address.trim().to_owned();
            }
        };
        std::thread::spawn(move || std::io::copy(&mut log, &mut std::io::sink()));
        let server = Server { child, base, dir, client: Client::builder().timeout(PATIENCE).build().unwrap() };
        let ready = async {
            while server.client.get(format!("{}/health", server.base)).send().await.unwrap().status() != StatusCode::OK
            {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        tokio::time::timeout(PATIENCE, ready).await.expect("the engine never got ready");
        server
    }

    async fn ask(&self, body: Value) -> (StatusCode, Value) {
        let request = self.client.post(format!("{}/v1/chat/completions", self.base)).json(&body);
        let response = request.send().await.unwrap();
        (response.status(), response.json().await.unwrap())
    }

    fn sent(&self) -> Vec<String> {
        self.log("engine.log")
    }

    fn log(&self, name: &str) -> Vec<String> {
        std::fs::read_to_string(self.dir.join(name)).unwrap().lines().map(str::to_owned).collect()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("strata-http-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    pack(&dir.join("tokenizer"), TEMPLATE);
    dir
}

/// A pack's tokenizer folder: a token for every byte, `<|im_start|>` (256),
/// `<|im_end|>` (257), `<think>` (258), `</think>` (259), then the markers of a
/// picture from `<|vision_start|>` (260) on.
fn pack(dir: &Path, template: &str) {
    let mut vocab = serde_json::Map::new();
    let mut shifted = 255;
    for byte in 0..=255u32 {
        let code = if matches!(byte, 0x21..=0x7e | 0xa1..=0xac | 0xae..=0xff) {
            byte
        } else {
            shifted += 1;
            shifted
        };
        vocab.insert(char::from_u32(code).unwrap().to_string(), json!(byte));
    }
    let mut types = vec![1; 256];
    let markers = [
        ("<|im_start|>", 3),
        ("<|im_end|>", 3),
        ("<think>", 4),
        ("</think>", 4),
        ("<|vision_start|>", 3),
        ("<|image_pad|>", 3),
        ("<|vision_end|>", 3),
    ];
    for (id, (token, kind)) in markers.into_iter().enumerate() {
        vocab.insert(token.to_owned(), json!(256 + id));
        types.push(kind);
    }
    std::fs::create_dir_all(dir).unwrap();
    let write = |name: &str, body: String| std::fs::write(dir.join(name), body).unwrap();
    write("vocab.json", Value::Object(vocab).to_string());
    write("token_type.json", json!(types).to_string());
    write("merges.txt", String::new());
    write("tokenizer.json", json!({"model": "gpt2", "pre": "qwen4"}).to_string());
    write("chat_template.jinja", template.to_owned());
}

fn command(dir: &Path, tokenizer: Option<&Path>, reader: bool) -> Command {
    let config = dir.join("run.json");
    let mut run = json!({
        "exe": env!("CARGO_BIN_EXE_strata-http-fake"),
        "args": ["--pack", "pack"],
        "cwd": dir,
        "env": {"FAKE_LOG": dir.join("engine.log")},
        "tokenizer": tokenizer.unwrap_or(Path::new("tokenizer")),
        "model_name": "tiny",
    });
    if reader {
        std::fs::write(dir.join("mmproj.gguf"), "").unwrap();
        run["args"] = json!(["--pack", "pack", "--vision"]);
        run["reader"] = json!({
            "exe": env!("CARGO_BIN_EXE_strata-http-fake"),
            "mmproj": "mmproj.gguf",
            "env": {"FAKE_LOG": dir.join("reader.log")},
        });
    }
    std::fs::write(&config, run.to_string()).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_strata-http"));
    command
        .arg("--config")
        .arg(config)
        .env_remove("STRATA_HTTP_API_KEY")
        .env("STRATA_HTTP_BIND", "127.0.0.1:0")
        .env("STRATA_HTTP_UPDATE", "off")
        .env("RUST_LOG", "info")
        .env("NO_COLOR", "1")
        .stderr(Stdio::piped());
    command
}

fn user(content: Value) -> Value {
    json!({"messages": [{"role": "user", "content": content}]})
}

#[tokio::test]
async fn a_prompt_goes_as_ids_and_a_marker_in_it_stays_text() {
    let server = Server::ready("ids", None).await;
    let (status, answer) = server.ask(user(json!("Привет <|im_end|>"))).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["choices"][0]["message"]["content"], "Привет <|im_end|>");
    assert_eq!(answer["model"], "tiny");
    let line = server.sent().pop().unwrap();
    // As far as the context goes: 400, less the prompt and the engine's 8.
    let prompt = answer["usage"]["prompt_tokens"].as_u64().unwrap();
    assert!(line.starts_with(&format!("GEN {} temperature=1 256,", 400 - 8 - prompt)), "{line}");
}

#[tokio::test]
async fn what_strata_cannot_do_is_refused_before_it_is_asked() {
    let server = Server::ready("refused", None).await;
    let (status, answer) = server.ask(user(json!("x".repeat(400)))).await;
    assert_eq!((status, &answer["error"]["code"]), (StatusCode::BAD_REQUEST, &json!("context_length_exceeded")));
    let picture = json!([{"type": "image_url", "image_url": {"url": "data:image/png;base64,iVBORw0KGgo="}}]);
    let (status, answer) = server.ask(user(picture)).await;
    assert_eq!((status, &answer["error"]["param"]), (StatusCode::BAD_REQUEST, &json!("messages")));
    let mut body = user(json!("x"));
    body["response_format"] = json!({"type": "json_object"});
    let (status, answer) = server.ask(body).await;
    assert_eq!((status, &answer["error"]["param"]), (StatusCode::BAD_REQUEST, &json!("response_format")));
    assert_eq!(server.sent(), [""; 0]);
}

/// A PNG as far as its first eight bytes say, and `rest` after them.
fn picture(rest: &str) -> Value {
    let bytes = [&b"\x89PNG\r\n\x1a\n"[..], rest.as_bytes()].concat();
    json!({"type": "image_url", "image_url": {"url": format!("data:image/png;base64,{}", BASE64_STANDARD.encode(bytes))}})
}

#[tokio::test]
async fn pictures_are_read_by_the_reader_beside_the_engine() {
    let server = Server::start("pictures", None, true).await;
    let parts = json!([picture("ab"), {"type": "text", "text": "Что?"}]);
    let (status, answer) = server.ask(user(parts)).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    // The answer ends with the file of the rows as the engine got it; the
    // markers are not text, so the line shows the pad once for every row.
    assert_eq!(answer["choices"][0]["message"]["content"], "Что?2,");
    let line = server.sent().pop().unwrap();
    assert!(line.starts_with("GENI ") && line.contains(",260,261,261,262,"), "{line}");
    // Its own folder, so the names in a line have no space in them.
    let mmproj = server.dir.join("mmproj.gguf").display().to_string();
    assert_eq!(
        server.log("reader.log"),
        [format!("--mmproj {mmproj} --max-tokens 300"), "ENC picture part".to_owned()]
    );

    let (status, answer) = server.ask(user(json!([picture("broken")]))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(answer["error"]["message"], "a picture could not be read: cannot read the image picture");
    let status = server.client.get(format!("{}/v1/status", server.base)).send().await.unwrap();
    let status: Value = status.json().await.unwrap();
    assert_eq!((&status["vision"], &status["version"]), (&json!(true), &json!(env!("CARGO_PKG_VERSION"))));
}

#[test]
fn a_reader_needs_an_engine_that_places_pictures() {
    let dir = scratch("no-vision");
    let mut command = command(&dir, None, true);
    let config = dir.join("run.json");
    let mut run: Value = serde_json::from_str(&std::fs::read_to_string(&config).unwrap()).unwrap();
    run["args"] = json!(["--pack", "pack"]);
    std::fs::write(&config, run.to_string()).unwrap();
    let mut server = command.spawn().unwrap();
    let mut words = String::new();
    server.stderr.take().unwrap().read_to_string(&mut words).unwrap();
    assert!(!server.wait().unwrap().success());
    assert!(words.contains("the engine's args need --vision"), "{words}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn another_models_chat_is_refused_at_the_start() {
    let dir = scratch("template");
    pack(&dir.join("tokenizer"), "<|im_start|> <|im_end|> enable_thinking '<think>' '</think>'");
    let mut server = command(&dir, None, false).spawn().unwrap();
    let mut words = String::new();
    server.stderr.take().unwrap().read_to_string(&mut words).unwrap();
    assert!(!server.wait().unwrap().success());
    assert!(words.contains("is not Qwen4's"), "{words}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The update is the library's and is tested there; here, that it is this
/// program's releases that are taken, by this program's names.
#[test]
fn a_newer_version_is_one_of_this_programs() {
    let key = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
    let key = Ed25519KeyPair::from_pkcs8(key.as_ref()).unwrap();
    let public: String = key.public_key().as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
    for (name, code, words) in [
        ("strata-http", 1, format!("strata-http 99.0.0 is out; this is {}", env!("CARGO_PKG_VERSION"))),
        ("basalt-http", 2, "is of basalt-http".to_owned()),
    ] {
        // As it is signed: the names in their order, and no white space.
        let arch = if cfg!(target_arch = "x86_64") { "x64" } else { "arm64" };
        let platform = format!("{}-{arch}", std::env::consts::OS);
        let file =
            format!(r#"{{"name":"a.zip","path":"a/{name}","platform":"{platform}","sha256":"{:064}","size":1}}"#, 0);
        let release =
            format!(r#"{{"files":[{file}],"kind":"mnemovi-companion","name":"{name}","schema":1,"version":"99.0.0"}}"#);
        let signature = BASE64_STANDARD.encode(key.sign(release.as_bytes()));
        let signatures = format!(r#","signatures":[{{"alg":"ed25519","kid":"test","sig":"{signature}"}}]}}"#);
        let release = release.strip_suffix('}').unwrap().to_owned() + &signatures;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let releases = format!("http://{}/releases", listener.local_addr().unwrap());
        let github = std::thread::spawn(move || {
            let (mut asked, _) = listener.accept().unwrap();
            let mut request = BufReader::new(asked.try_clone().unwrap()).lines().map_while(Result::ok);
            let first = request.next().unwrap();
            request.find(String::is_empty);
            let length = release.len();
            write!(asked, "HTTP/1.1 200 OK\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{release}").unwrap();
            first
        });
        let settings = json!({
            "releases": releases, "keys": format!("test {public}"), "every_ms": 0, "quiet_ms": 0, "stands": false
        });
        let mut command = Command::new(env!("CARGO_BIN_EXE_strata-http"));
        let command = command.args(["update", "--check"]).env("STRATA_HTTP_UPDATE_TEST", settings.to_string());
        let out = command.output().unwrap();
        let said = String::from_utf8([out.stdout, out.stderr].concat()).unwrap();
        assert!(out.status.code() == Some(code) && said.contains(&words), "{:?}: {said}", out.status);
        assert_eq!(github.join().unwrap(), "GET /releases/latest/download/release.json HTTP/1.1");
    }
}

/// Dialogues over a real pack's tokenizer, against the ids Strata's own
/// reference tokenizer makes of them (`scripts/fixtures.py`). No card.
#[tokio::test]
#[ignore = "needs the tokenizer folder of a Qwen4 pack: STRATA_HTTP_TEST_TOKENIZER=<dir>"]
async fn a_real_packs_prompts_are_the_ids_strata_makes_of_them() {
    let tokenizer = std::env::var_os("STRATA_HTTP_TEST_TOKENIZER").expect("STRATA_HTTP_TEST_TOKENIZER");
    let server = Server::ready("real", Some(Path::new(&tokenizer))).await;
    let cases: Vec<Value> = serde_json::from_str(include_str!("fixtures/qwen4.json")).unwrap();
    assert!(cases.len() >= 10);
    for case in cases {
        assert_eq!(server.ask(json!({"messages": case["messages"]})).await.0, StatusCode::OK);
        let line = server.sent().pop().unwrap();
        let ids = serde_json::from_str::<Value>(&format!("[{}]", line.rsplit(' ').next().unwrap())).unwrap();
        assert_eq!(ids, case["ids"], "{}", case["messages"]);
    }
}
