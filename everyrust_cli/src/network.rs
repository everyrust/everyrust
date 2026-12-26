//! Lets a phone in the same network reach this computer.
//!
//! The phone scans a code in the terminal, which has the address of a small page. The page opens
//! the app, or gives an Android phone the `.apk`. Its address has a secret, which is new each
//! time, so others in the network get nothing.

use std::{
    fmt::Write as _,
    fs::File,
    io::{self, BufRead, BufReader, Read, Write},
    net::{IpAddr, Ipv4Addr, TcpListener, TcpStream, UdpSocket},
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
    thread,
    time::Duration,
};

use anyhow::{Context, Result, anyhow, bail, ensure};
use qrcode::{EcLevel, QrCode, render::unicode::Dense1x2};

use crate::{app::App, arguments::Mode};

/// Where phones find this computer, and the secret that they need.
#[derive(Clone)]
pub struct Network {
    address: Ipv4Addr,
    pub key: String,
}

impl Network {
    /// `address` is the one of this computer, if the user has chosen it.
    pub fn new(address: Option<Ipv4Addr>) -> Result<Self> {
        let address = address.map_or_else(own_address, Ok)?;
        // The apps don't connect to others.
        ensure!(
            address.is_private() || address.is_link_local(),
            "{address} is not an address in a local network. With a VPN, turn it off, or give \
             the address of this computer in the Wi-Fi with --host"
        );
        let mut secret = [0; 16];
        getrandom::fill(&mut secret).map_err(|error| anyhow!("no random numbers: {error}"))?;
        let key = secret.iter().fold(String::new(), |mut key, byte| {
            let _ = write!(key, "{byte:02x}");
            key
        });
        Ok(Self { address, key })
    }

    /// For the variable `EVERYRUST_DEV` of an app that is opened from here.
    pub fn variable(&self) -> String {
        format!("{}:{} {}", self.address, everyrust_dev::PORT, self.key)
    }

    /// The link that connects the debug version of an app. Both platforms have the same.
    fn link(&self, id: &str) -> String {
        let port = everyrust_dev::PORT;
        format!(
            "everyrust-dev.{id}://connect?at={}:{port}&key={}",
            self.address, self.key
        )
    }
}

/// The one in the network that leads to the internet.
fn own_address() -> Result<Ipv4Addr> {
    // This sends nothing. It only chooses the network.
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    let address = socket
        .connect((Ipv4Addr::new(192, 0, 2, 1), 9))
        .and_then(|()| socket.local_addr());
    match address.map(|address| address.ip()) {
        Ok(IpAddr::V4(address)) if !address.is_loopback() => Ok(address),
        _ => bail!("this computer is in no network. Connect it to the same Wi-Fi as the phone"),
    }
}

/// What the page offers.
pub enum Offer {
    /// To connect the app `ios` or `android`. An Android phone can also get the app.
    Connect {
        app: App,
        ios: Option<String>,
        android: Option<String>,
    },
    /// Only this file.
    Apk(PathBuf),
}

enum Apk {
    NotBuilt,
    Building,
    Ready(PathBuf),
    Failed,
}

struct Page {
    name: String,
    network: Network,
    offer: Offer,
    apk: Mutex<Apk>,
}

/// Serves the page, and shows the code for it.
pub fn share(name: String, network: &Network, offer: Offer) -> Result<()> {
    let listener = TcpListener::bind((network.address, 0))
        .with_context(|| format!("could not listen on {}", network.address))?;
    let port = listener.local_addr()?.port();
    let address = format!("http://{}:{port}/{}", network.address, network.key);
    let apk = match &offer {
        Offer::Apk(file) => Apk::Ready(file.clone()),
        Offer::Connect { .. } => Apk::NotBuilt,
    };
    let page = Arc::new(Page {
        name,
        network: network.clone(),
        offer,
        apk: Mutex::new(apk),
    });
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let page = Arc::clone(&page);
            // An error only says that the phone has closed the page.
            thread::spawn(move || page.answer(stream));
        }
    });
    println!("\n{}\n", code(&address)?);
    println!("Scan it with the camera of a phone in the same Wi-Fi, or open");
    println!("{address}");
    println!();
    println!(
        "If the page doesn't open, the Wi-Fi keeps its devices apart, as many at work do. Use"
    );
    println!("the hotspot of the phone for both, or a cable.");
    Ok(())
}

/// Dark on light, also in a dark terminal. Some cameras don't read the opposite.
fn code(text: &str) -> Result<String> {
    let code = QrCode::with_error_correction_level(text, EcLevel::L)?;
    let code = code
        .render::<Dense1x2>()
        .dark_color(Dense1x2::Dark)
        .light_color(Dense1x2::Light)
        .build();
    let lines = code
        .lines()
        .map(|line| format!("  \x1b[30;107m{line}\x1b[0m"));
    Ok(lines.collect::<Vec<_>>().join("\n"))
}

impl Page {
    fn answer(self: &Arc<Self>, mut stream: TcpStream) -> io::Result<()> {
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        stream.set_write_timeout(Some(Duration::from_secs(60)))?;
        // A request is short, and this doesn't keep more of it.
        let mut lines = BufReader::new((&stream).take(16 * 1024)).lines();
        let request = lines.next().transpose()?.unwrap_or_default();
        let mut is_android = false;
        for line in lines {
            let line = line?;
            if line.is_empty() {
                break;
            }
            let line = line.to_ascii_lowercase();
            is_android |= line.starts_with("user-agent:") && line.contains("android");
        }
        let path = request.split(' ').nth(1).unwrap_or_default();
        let Some(path) = after_key(path, &self.network.key) else {
            return respond(&mut stream, "404 Not Found", "text/plain", b"Not found");
        };
        match path {
            "/install" => {
                self.build();
                self.html(&mut stream, is_android)
            }
            "/app.apk" => self.send_apk(&mut stream),
            _ => self.html(&mut stream, is_android),
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, Apk> {
        self.apk.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Only when a phone wants it, because most have the app already.
    fn build(self: &Arc<Self>) {
        let mut state = self.state();
        if !matches!(*state, Apk::NotBuilt | Apk::Failed) {
            return;
        }
        *state = Apk::Building;
        drop(state);
        let page = Arc::clone(self);
        thread::spawn(move || {
            let Offer::Connect { app, .. } = &page.offer else {
                return;
            };
            println!("A phone wants to install the app");
            let state = match app.build_apk(Mode::Debug) {
                Ok(apk) => Apk::Ready(apk.file),
                Err(error) => {
                    eprintln!("Error: {error:#}");
                    Apk::Failed
                }
            };
            *page.state() = state;
        });
    }

    fn send_apk(&self, stream: &mut TcpStream) -> io::Result<()> {
        let file = match &*self.state() {
            Apk::Ready(file) => file.clone(),
            _ => return respond(stream, "404 Not Found", "text/plain", b"Not built yet"),
        };
        let mut file = File::open(file)?;
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/vnd.android.package-archive\r\n\
             Content-Disposition: attachment; filename=\"{}.apk\"\r\nContent-Length: {}\r\n\
             Cache-Control: no-store\r\nConnection: close\r\n\r\n",
            self.name,
            file.metadata()?.len()
        )?;
        io::copy(&mut file, stream).map(|_| ())
    }

    fn html(&self, stream: &mut TcpStream, is_android: bool) -> io::Result<()> {
        let key = &self.network.key;
        let mut body = String::new();
        let mut head = String::new();
        if let Offer::Connect { ios, android, .. } = &self.offer {
            let id = if is_android { android } else { ios };
            match id {
                Some(id) => {
                    let link = self.network.link(id).replace('&', "&amp;");
                    let _ = write!(
                        body,
                        "<p><a class=\"main\" href=\"{link}\">Open the app</a></p>"
                    );
                }
                None => body += "<p>There is no app for this phone.</p>",
            }
            if !is_android {
                body += "<p>Is the app not on this iPhone yet? Connect the iPhone with a cable, \
                         and use <code>everyrust run -d ios</code> once.</p>";
            }
        }
        if is_android {
            let install = match &*self.state() {
                Apk::NotBuilt => {
                    format!("<p><a href=\"/{key}/install\">Install the app on this phone</a></p>")
                }
                Apk::Building => {
                    // Not to this address, which would build it again after an error.
                    head = format!("<meta http-equiv=\"refresh\" content=\"3;url=/{key}\">");
                    format!(
                        "<p>The computer builds the app. This can take some minutes.</p>\
                         <p><a href=\"/{key}\">Look again</a></p>"
                    )
                }
                Apk::Ready(_) => format!(
                    "<p><a href=\"/{key}/app.apk\">Download the app</a></p>\
                     <p>Then open the file. Android asks if this browser may install apps.</p>"
                ),
                Apk::Failed => format!(
                    "<p>The app could not be built. The terminal says why.</p>\
                     <p><a href=\"/{key}/install\">Try again</a></p>"
                ),
            };
            body += &install;
        } else if matches!(self.offer, Offer::Apk(_)) {
            body += "<p>This is an app for Android. Open this page on an Android phone.</p>";
        }
        let html = format!(
            "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
             <meta name=\"viewport\" content=\"width=device-width\">\
             <meta name=\"color-scheme\" content=\"light dark\">{head}<title>{name}</title>\
             <style>body{{font:1.1rem system-ui;margin:3rem 1.5rem}}.main{{font-size:1.4rem}}\
             </style></head><body><h1>{name}</h1>{body}</body></html>",
            name = self.name
        );
        respond(
            stream,
            "200 OK",
            "text/html; charset=utf-8",
            html.as_bytes(),
        )
    }
}

/// The part of the path after the secret, or nothing if that is wrong.
fn after_key<'a>(path: &'a str, key: &str) -> Option<&'a str> {
    let rest = path.strip_prefix('/')?.strip_prefix(key)?;
    (rest.is_empty() || rest.starts_with('/')).then_some(rest)
}

fn respond(stream: &mut TcpStream, status: &str, kind: &str, body: &[u8]) -> io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network() -> Network {
        Network::new(Some(Ipv4Addr::new(192, 168, 1, 5))).unwrap()
    }

    #[test]
    fn each_time_has_its_own_secret() {
        let (one, other) = (network(), network());
        assert_eq!(one.key.len(), 32);
        assert_ne!(one.key, other.key);
        assert!(Network::new(Some(Ipv4Addr::new(8, 8, 8, 8))).is_err());
    }

    #[test]
    fn only_the_secret_opens_the_page() {
        assert_eq!(after_key("/abc", "abc"), Some(""));
        assert_eq!(after_key("/abc/app.apk", "abc"), Some("/app.apk"));
        for wrong in ["/", "", "/abcd", "/ab", "/app.apk", "abc"] {
            assert_eq!(after_key(wrong, "abc"), None, "{wrong}");
        }
    }

    #[test]
    fn a_phone_gets_the_file_only_with_the_secret() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("app.apk");
        std::fs::write(&file, "the app").unwrap();
        let page = Arc::new(Page {
            name: "my-app".into(),
            network: network(),
            offer: Offer::Apk(file.clone()),
            apk: Mutex::new(Apk::Ready(file)),
        });
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let key = page.network.key.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                page.answer(stream).unwrap();
            }
        });
        let get = |path: &str| {
            let mut stream = TcpStream::connect(address).unwrap();
            write!(stream, "GET {path} HTTP/1.1\r\nUser-Agent: Android\r\n\r\n").unwrap();
            let mut answer = String::new();
            stream.read_to_string(&mut answer).unwrap();
            answer
        };
        assert!(get(&format!("/{key}")).contains(&format!("/{key}/app.apk")));
        assert!(get(&format!("/{key}/app.apk")).ends_with("\r\n\r\nthe app"));
        for path in ["/", "/app.apk", "/wrong/app.apk"] {
            assert!(get(path).starts_with("HTTP/1.1 404"), "{path}");
        }
    }
}
