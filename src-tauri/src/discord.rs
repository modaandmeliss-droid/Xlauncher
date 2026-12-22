use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde_json::{json, Value};

// Application ID з https://discord.com/developers/applications
// Назва застосунку там = текст статусу. Порожньо: статус вимкнено.
const APP_ID: &str = "1584962961687056529";

// Кнопка «Завантажити» у статусі, напр. https://github.com/нік/репозиторій/releases/latest
// Порожньо: без кнопки.
const DOWNLOAD_URL: &str = "https://github.com/modaandmeliss-droid/XLauncher/releases/latest";

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;

pub struct Presence(Sender<Option<String>>);

impl Presence {
    /// `Some("Minecraft 1.21.11")` під час гри, `None` у лаунчері.
    pub fn set(&self, details: Option<String>) {
        let _ = self.0.send(details);
    }
}

pub fn start() -> Presence {
    let (tx, rx) = mpsc::channel();
    if !APP_ID.is_empty() {
        thread::spawn(move || run(rx));
    }
    Presence(tx)
}

fn send(pipe: &mut File, op: u32, body: &Value) -> io::Result<()> {
    let body = body.to_string();
    let mut frame = Vec::with_capacity(8 + body.len());
    frame.extend(op.to_le_bytes());
    frame.extend((body.len() as u32).to_le_bytes());
    frame.extend(body.as_bytes());
    pipe.write_all(&frame)?;

    // Discord відповідає на кожне повідомлення; все, крім FRAME, означає відмову
    let mut head = [0u8; 8];
    pipe.read_exact(&mut head)?;
    let reply = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
    let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
    io::copy(&mut pipe.take(len.into()), &mut io::sink())?;
    if reply != FRAME {
        return Err(io::Error::other("discord closed the connection"));
    }
    Ok(())
}

fn connect() -> Option<File> {
    (0..10).find_map(|n| {
        let path = format!(r"\\?\pipe\discord-ipc-{n}");
        let mut pipe = OpenOptions::new().read(true).write(true).open(path).ok()?;
        send(&mut pipe, HANDSHAKE, &json!({ "v": 1, "client_id": APP_ID })).ok()?;
        Some(pipe)
    })
}

fn run(rx: Receiver<Option<String>>) {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let mut details: Option<String> = None;
    let mut pipe = None;
    let mut nonce = 0u64;
    loop {
        // Discord могли запустити пізніше або перезапустити, тому повторюємо
        if pipe.is_none() {
            pipe = connect();
        }
        if let Some(open) = pipe.as_mut() {
            nonce += 1;
            let mut activity = json!({ "timestamps": { "start": since } });
            if let Some(text) = &details {
                activity["details"] = json!(text);
            }
            if !DOWNLOAD_URL.is_empty() {
                activity["buttons"] = json!([{ "label": "Завантажити XLauncher", "url": DOWNLOAD_URL }]);
            }
            let message = json!({
                "cmd": "SET_ACTIVITY",
                "args": { "pid": std::process::id(), "activity": activity },
                "nonce": nonce.to_string(),
            });
            if send(open, FRAME, &message).is_err() {
                pipe = None;
            }
        }
        match rx.recv_timeout(Duration::from_secs(15)) {
            Ok(next) => details = next,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}
