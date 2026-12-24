//! What the renderers connect to.
//!
//! Each app opens two connections. The first message of both is [`HELLO`], what it is for, and
//! the name of the app. On `calls`, the app asks and waits for the answer. On `changes`, it
//! gets a message when there is new code, and then asks for it on `calls`. So nothing changes
//! while the app waits for something else.

use std::{
    io,
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, PoisonError},
    thread,
    time::Duration,
};

use anyhow::{Context, Result};
use serde_json::{Value, json};

use crate::app::{App, read, write};

/// Says that this is an Everyrust app, and the version of the protocol. A web page can't send
/// it, because a browser starts with something else.
const HELLO: &str = "everyrust 1";

#[derive(Default)]
struct Code {
    version: u64,
    library: PathBuf,
}

/// The newest code.
#[derive(Clone, Default)]
pub struct Shared(Arc<(Mutex<Code>, Condvar)>);

impl Shared {
    pub fn publish(&self, library: PathBuf) {
        let (code, changed) = &*self.0;
        let mut code = code.lock().unwrap_or_else(PoisonError::into_inner);
        code.version += 1;
        code.library = library;
        drop(code);
        changed.notify_all();
    }

    /// Waits until the code is newer than `version`, and gives its version.
    fn after(&self, version: u64) -> u64 {
        let (code, changed) = &*self.0;
        let code = code.lock().unwrap_or_else(PoisonError::into_inner);
        let code = changed
            .wait_while(code, |code| code.version <= version)
            .unwrap_or_else(PoisonError::into_inner);
        code.version
    }

    fn version(&self) -> u64 {
        let code = self.0.0.lock();
        code.unwrap_or_else(PoisonError::into_inner).version
    }

    fn library(&self) -> PathBuf {
        let code = self.0.0.lock();
        code.unwrap_or_else(PoisonError::into_inner).library.clone()
    }
}

/// Serve `library`. It listens only for this computer. Android phones come through their cable.
pub fn start(name: &str, port: u16, library: PathBuf) -> Result<Shared> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).with_context(|| {
        format!("could not listen on port {port}. Is `everyrust dev` running already?")
    })?;
    let shared = Shared::default();
    shared.publish(library);
    let (name, code) = (name.to_string(), shared.clone());
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (name, code) = (name.clone(), code.clone());
            // An error only says that the app was closed.
            thread::spawn(move || welcome(stream, &name, &code));
        }
    });
    Ok(shared)
}

fn welcome(mut stream: TcpStream, name: &str, code: &Shared) -> io::Result<()> {
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let hello = read(&mut stream)?;
    let hello = String::from_utf8_lossy(&hello);
    let mut hello = hello.lines();
    if hello.next() != Some(HELLO) {
        return Ok(());
    }
    let kind = hello.next();
    let app = hello.next().unwrap_or_default();
    if app != name {
        println!("{app} is another app, so it runs with its own code");
        return write(&mut stream, b"another app");
    }
    write(&mut stream, b"welcome")?;
    stream.set_read_timeout(None)?;
    match kind {
        Some("changes") => tell(stream, code),
        _ => Session::default().serve(stream, code),
    }
}

fn tell(mut stream: TcpStream, code: &Shared) -> io::Result<()> {
    let mut version = code.version();
    loop {
        version = code.after(version);
        write(&mut stream, b"changed")?;
    }
}

/// One open app.
#[derive(Default)]
struct Session {
    app: Option<App>,
    history: Vec<Value>,
}

impl Session {
    fn serve(mut self, mut stream: TcpStream, code: &Shared) -> io::Result<()> {
        loop {
            let request = read(&mut stream)?;
            let reply = match request.first() {
                Some(b's') => self.start(code),
                Some(b'l') => self.reload(code),
                _ => self.ask(&request, code),
            };
            let reply = reply.unwrap_or_else(|error| {
                println!("{error:#}");
                let error = format!("{error:#}. See the terminal of `everyrust dev`");
                let reply = json!({ "patches": [], "effects": [], "error": error });
                reply.to_string().into_bytes()
            });
            write(&mut stream, &reply)?;
        }
    }

    fn start(&mut self, code: &Shared) -> Result<Vec<u8>> {
        self.history.clear();
        println!("An app connected");
        self.replace(code, b"s")
    }

    /// The same place in the newest code.
    fn reload(&mut self, code: &Shared) -> Result<Vec<u8>> {
        let mut request = b"p".to_vec();
        serde_json::to_writer(&mut request, &self.history)?;
        self.replace(code, &request)
    }

    fn replace(&mut self, code: &Shared, request: &[u8]) -> Result<Vec<u8>> {
        // If this fails, the history stays, and the next change can use it.
        self.app = None;
        let mut app = App::start(&code.library())?;
        let answer = app
            .ask(request)
            .context("the app panicked when it started")?;
        self.history = answer.history;
        self.app = Some(app);
        Ok(answer.reply)
    }

    fn ask(&mut self, request: &[u8], code: &Shared) -> Result<Vec<u8>> {
        let app = self.app.as_mut().context("the app doesn't run")?;
        if let Ok(answer) = app.ask(request) {
            self.history.extend(answer.history);
            return Ok(answer.reply);
        }
        // What made it panic is not in the history, so the app goes on as if the user had not
        // done it.
        println!("The app panicked. It goes back to where it was before");
        self.reload(code)
    }
}
