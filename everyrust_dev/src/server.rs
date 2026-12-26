//! What the renderers connect to.
//!
//! Each app opens two connections. The first message of both is [`HELLO`], what it is for, and
//! the name of the app. If it comes from another device, a secret comes after that. On `calls`, the app asks and waits for the answer. On `changes`, it
//! gets a message when there is new code, and then asks for it on `calls`. So nothing changes
//! while the app waits for something else.

use std::{
    io,
    net::{IpAddr, Ipv4Addr, TcpListener, TcpStream},
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, PoisonError},
    thread,
    time::Duration,
};

use anyhow::{Context, Result};
use serde_json::{Value, json};
use socket2::{SockRef, TcpKeepalive};

use crate::app::{App, read, read_up_to, write};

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

/// The first message is short. Whoever sends it is not known yet.
const LONGEST_HELLO: u32 = 1024;

/// Serve `library`. It listens only for this computer. Android phones come through their cable.
/// With `key`, it also listens for others in the network, who have to know it.
pub fn start(name: &str, port: u16, key: Option<&str>, library: PathBuf) -> Result<Shared> {
    let address = if key.is_some() {
        Ipv4Addr::UNSPECIFIED
    } else {
        Ipv4Addr::LOCALHOST
    };
    let listener = TcpListener::bind((address, port)).with_context(|| {
        format!("could not listen on port {port}. Is `everyrust dev` running already?")
    })?;
    let shared = Shared::default();
    shared.publish(library);
    let (name, code) = (name.to_string(), shared.clone());
    let key = key.map(ToOwned::to_owned);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (name, key, code) = (name.clone(), key.clone(), code.clone());
            // An error only says that the app was closed.
            thread::spawn(move || welcome(stream, &name, key.as_deref(), &code));
        }
    });
    Ok(shared)
}

/// Can `from` use the app? `given` is the secret that it knows.
fn is_allowed(from: IpAddr, key: Option<&str>, given: Option<&str>) -> bool {
    from.is_loopback() || (key.is_some() && key == given)
}

fn welcome(mut stream: TcpStream, name: &str, key: Option<&str>, code: &Shared) -> io::Result<()> {
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let hello = read_up_to(LONGEST_HELLO, &mut stream)?;
    let hello = String::from_utf8_lossy(&hello);
    let mut hello = hello.lines();
    if hello.next() != Some(HELLO) {
        return Ok(());
    }
    let kind = hello.next();
    let app = hello.next().unwrap_or_default();
    if !is_allowed(stream.peer_addr()?.ip(), key, hello.next()) {
        return write(&mut stream, b"not allowed");
    }
    if app != name {
        println!("{app} is another app, so it runs with its own code");
        return write(&mut stream, b"another app");
    }
    write(&mut stream, b"welcome")?;
    stream.set_read_timeout(None)?;
    stay_in_touch(&stream)?;
    match kind {
        Some("changes") => tell(stream, code),
        _ => Session::default().serve(stream, code),
    }
}

/// A phone that loses its Wi-Fi says nothing. Without this, its session and the process of its
/// app would wait for it until the command stops.
fn stay_in_touch(stream: &TcpStream) -> io::Result<()> {
    let keepalive = TcpKeepalive::new()
        .with_time(Duration::from_secs(10))
        .with_interval(Duration::from_secs(5));
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    let keepalive = keepalive.with_retries(3);
    SockRef::from(stream).set_tcp_keepalive(&keepalive)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_devices_need_the_secret() {
        let (here, phone) = ("127.0.0.1", "192.168.1.7");
        let is_allowed = |from: &str, key, given| is_allowed(from.parse().unwrap(), key, given);
        assert!(is_allowed(here, None, None));
        assert!(is_allowed(here, Some("a"), None));
        assert!(is_allowed(phone, Some("a"), Some("a")));
        assert!(!is_allowed(phone, Some("a"), Some("b")));
        assert!(!is_allowed(phone, Some("a"), None));
        assert!(!is_allowed(phone, None, None));
        assert!(!is_allowed(phone, None, Some("a")));
    }

    #[test]
    fn a_long_first_message_is_refused() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let mut phone = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (stream, _) = listener.accept().unwrap();
        write(&mut phone, &[b'a'; 2000]).unwrap();
        assert!(welcome(stream, "app", None, &Shared::default()).is_err());
    }

    #[test]
    fn a_phone_that_is_gone_is_found_out() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let _phone = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (stream, _) = listener.accept().unwrap();
        stay_in_touch(&stream).unwrap();
        let socket = SockRef::from(&stream);
        assert!(socket.keepalive().unwrap());
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        assert_eq!(
            socket.tcp_keepalive_time().unwrap(),
            Duration::from_secs(10)
        );
    }
}
