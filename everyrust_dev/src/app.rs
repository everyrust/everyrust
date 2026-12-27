//! The process that runs the app, and how the server talks to it.
//!
//! It is a process of its own, so a panic in the app doesn't stop the server. What the app
//! prints goes to the terminal, so the two use a connection and not the output.

use std::{
    env,
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::Path,
    process::{Child, Command},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;

use crate::RUN_APP;

/// More than this is a mistake, or not from an app.
const LONGEST: u32 = 256 * 1024 * 1024;

/// Each message has its length in front.
pub fn read(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    read_up_to(LONGEST, stream)
}

/// Fails if the message is longer than `longest`.
pub fn read_up_to(longest: u32, stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut length = [0; 4];
    stream.read_exact(&mut length)?;
    let length = u32::from_be_bytes(length);
    if length > longest {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut message = vec![0; length as usize];
    stream.read_exact(&mut message)?;
    Ok(message)
}

pub fn write(stream: &mut TcpStream, message: &[u8]) -> io::Result<()> {
    let length = u32::try_from(message.len()).map_err(|_| io::ErrorKind::InvalidData)?;
    // In one piece, so that the network doesn't wait for more.
    let mut all = length.to_be_bytes().to_vec();
    all.extend_from_slice(message);
    stream.write_all(&all)
}

/// The app, in its process.
pub struct App {
    process: Child,
    stream: TcpStream,
}

pub struct Answer {
    /// For the renderer.
    pub reply: Vec<u8>,
    /// To add to the history.
    pub history: Vec<Value>,
}

impl App {
    pub fn start(library: &Path) -> Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let mut process = Command::new(env::current_exe()?)
            .arg(RUN_APP)
            .arg(library)
            .arg(listener.local_addr()?.port().to_string())
            .spawn()
            .context("could not start the app")?;
        // It could end before it connects.
        listener.set_nonblocking(true)?;
        let start = Instant::now();
        let stream = loop {
            match listener.accept() {
                Ok((stream, _)) => break stream,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
                Err(error) => bail!(error),
            }
            ensure!(process.try_wait()?.is_none(), "the app could not be loaded");
            if start.elapsed() > Duration::from_secs(20) {
                let _ = process.kill();
                bail!("the app doesn't start");
            }
            std::thread::sleep(Duration::from_millis(2));
        };
        stream.set_nonblocking(false)?;
        stream.set_nodelay(true)?;
        Ok(Self { process, stream })
    }

    /// Fails if the app panics.
    pub fn ask(&mut self, request: &[u8]) -> Result<Answer> {
        write(&mut self.stream, request)?;
        let mut answer = read(&mut self.stream)?;
        let (length, _) = answer.split_first_chunk().context("the answer is empty")?;
        let end = 4 + u32::from_be_bytes(*length) as usize;
        ensure!(end <= answer.len(), "the answer is too short");
        let history = serde_json::from_slice(&answer[end..])?;
        answer.truncate(end);
        answer.drain(..4);
        Ok(Answer {
            reply: answer,
            history,
        })
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

#[repr(C)]
struct Bytes {
    data: *mut u8,
    len: usize,
}

type Develop = unsafe extern "C" fn(*const u8, usize) -> Bytes;
type Free = unsafe extern "C" fn(Bytes);

/// Runs in the process of the app.
pub fn serve(library: &Path, port: u16) -> Result<()> {
    // SAFETY: it is the library that the server has just built from the app's code. What runs
    // when it is loaded is what the user wants to run.
    let library = unsafe { libloading::Library::new(library) }?;
    // SAFETY: `export_app!` defines both functions with these types.
    let (develop, free) = unsafe {
        (
            library
                .get::<Develop>(b"everyrust_develop")
                .context("the app doesn't use `export_app!`, or an older Everyrust")?,
            library.get::<Free>(b"everyrust_free")?,
        )
    };
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))?;
    stream.set_nodelay(true)?;
    // Ends when the server closes the connection, or is stopped itself.
    while let Ok(request) = read(&mut stream) {
        // SAFETY: the bytes stay valid during the call. The answer is valid until it is given
        // back, which happens once.
        unsafe {
            let answer = develop(request.as_ptr(), request.len());
            let bytes = std::slice::from_raw_parts(answer.data, answer.len);
            let result = write(&mut stream, bytes);
            free(answer);
            result?;
        }
    }
    Ok(())
}
