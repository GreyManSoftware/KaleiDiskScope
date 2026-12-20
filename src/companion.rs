// One short-lived, read-only snapshot. The only write accepted is a suggestion
// expressed as indices into this snapshot. Never deserialize a path from a peer.
use crate::{App, File, Type};
use rustls::{ServerConfig, ServerConnection, StreamOwned, pki_types::PrivatePkcs8KeyDer};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;

pub fn addresses() -> Vec<Ipv4Addr> {
    let mut a: Vec<_> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| match i.ip() {
            std::net::IpAddr::V4(ip)
                if ip.is_private()
                    || (ip.octets()[0] == 100 && (64..=127).contains(&ip.octets()[1])) =>
            {
                Some(ip)
            }
            _ => None,
        })
        .collect();
    a.sort();
    a.dedup();
    a.push(Ipv4Addr::LOCALHOST);
    a
}
#[derive(Serialize)]
struct Item {
    id: usize,
    name: String,
    path: String,
    source: String,
    kind: usize,
    size: u64,
    hidden: bool,
    eligible: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    token: String,
    action: String,
    ids: Vec<usize>,
}
pub struct Session {
    pub qr: iced::widget::svg::Handle,
    pub code: String,
    pub rows: Vec<File>,
    pub until: Instant,
    stop: Arc<AtomicBool>,
    pub incoming: mpsc::Receiver<Vec<usize>>,
}
impl Drop for Session {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}
struct Host {
    config: Arc<ServerConfig>,
    token: String,
    snapshot: Vec<u8>,
    allowed: Vec<bool>,
    stop: Arc<AtomicBool>,
    until: Instant,
}
impl Host {
    fn active(&self) -> bool {
        Instant::now() < self.until && !self.stop.load(Ordering::Acquire)
    }
    fn receive(&self, s: TcpStream, tx: &mpsc::Sender<Vec<usize>>) -> io::Result<()> {
        let deadline = (Instant::now() + Duration::from_secs(6)).min(self.until);
        s.set_nonblocking(false)?;
        s.set_write_timeout(Some(Duration::from_secs(4)))?;
        let mut conn = StreamOwned::new(
            ServerConnection::new(self.config.clone()).map_err(io::Error::other)?,
            s,
        );
        let mut read = |mut buf: &mut [u8]| -> io::Result<()> {
            while !buf.is_empty() && self.active() && Instant::now() < deadline {
                conn.sock.set_read_timeout(Some(Duration::from_secs(2)))?;
                let n = conn.read(buf)?;
                if n == 0 {
                    break;
                }
                buf = &mut buf[n..];
            }
            if buf.is_empty() {
                Ok(())
            } else {
                Err(io::ErrorKind::TimedOut.into())
            }
        };
        let mut len = [0; 4];
        read(&mut len)?;
        let n = u32::from_be_bytes(len) as usize;
        if n > 8192 {
            return Ok(());
        }
        let mut body = vec![0; n];
        read(&mut body)?;
        let req: Request = serde_json::from_slice(&body)?;
        if !self.active() || !bool::from(req.token.as_bytes().ct_eq(self.token.as_bytes())) {
            return Ok(());
        }
        let reply = match req.action.as_str() {
            "browse" if req.ids.is_empty() => self.snapshot.as_slice(),
            "propose"
                if !req.ids.is_empty()
                    && req.ids.len() <= self.allowed.len()
                    && req.ids.iter().all(|&i| self.allowed.get(i) == Some(&true)) =>
            {
                if tx.send(req.ids).is_err() {
                    return Ok(());
                }
                self.stop.store(true, Ordering::Release);
                br#"{"accepted":true}"#
            }
            _ => return Ok(()),
        };
        conn.write_all(&(reply.len() as u32).to_be_bytes())?;
        conn.write_all(reply)?;
        conn.conn.send_close_notify();
        conn.flush()
    }
}

impl Session {
    pub fn start(app: &App, ip: Ipv4Addr) -> Result<Self, Box<dyn std::error::Error>> {
        if app.data.rows.is_empty() || !addresses().contains(&ip) {
            return Err("Choose an available interface and a nonempty result set".into());
        }
        let rows = app.data.rows.clone();
        let items: Vec<_> = rows
            .iter()
            .enumerate()
            .map(|(id, f)| Item {
                id,
                name: f.display(),
                path: f.path().to_string_lossy().into_owned(),
                source: app.volumes[f.drive].name.clone(),
                size: f.size(),
                hidden: f.hidden,
                eligible: app.locked(f).is_none(),
                kind: Type::TYPES.iter().position(|k| *k == f.kind).unwrap_or(6),
            })
            .collect();
        let snapshot = serde_json::to_vec(&items)?;
        if snapshot.len() > 4_194_304 {
            return Err("Paths too long to share. Narrow your results.".into());
        }
        let cert = rcgen::generate_simple_self_signed(vec![ip.to_string()])?;
        let pin = format!("{:x}", Sha256::digest(cert.cert.der()));
        #[allow(deprecated)] // Use the same ring backend as rcgen across all three desktop targets.
        let config =
            ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                .with_protocol_versions(&[&rustls::version::TLS13])?
                .with_no_client_auth()
                .with_single_cert(
                    vec![cert.cert.der().clone()],
                    PrivatePkcs8KeyDer::from(cert.signing_key.serialize_der()).into(),
                )?;
        let mut key = [0; 32];
        getrandom::fill(&mut key).map_err(|_| "Pairing code unavailable")?;
        let token = key.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let listener = TcpListener::bind((ip, 0))?;
        listener.set_nonblocking(true)?;
        let code = format!("KDS1|{ip}|{}|{pin}|{token}", listener.local_addr()?.port());
        let svg = qrcode::QrCode::new(&code)?
            .render::<qrcode::render::svg::Color>()
            .min_dimensions(360, 360)
            .build();
        let qr = iced::widget::svg::Handle::from_memory(svg.into_bytes());
        let stop = Arc::new(AtomicBool::new(false));
        let until = Instant::now() + Duration::from_secs(600);
        let host = Host {
            config: Arc::new(config),
            token,
            snapshot,
            allowed: items.iter().map(|i| i.eligible).collect(),
            stop: stop.clone(),
            until,
        };
        let (tx, incoming) = mpsc::channel();
        thread::Builder::new()
            .name("companion".into())
            .spawn(move || {
                while host.active() {
                    match listener.accept() {
                        Ok((s, _)) => {
                            let _ = host.receive(s, &tx);
                        }
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(80))
                        }
                        Err(_) => break,
                    }
                }
            })?;
        Ok(Self {
            qr,
            code,
            stop,
            until,
            incoming,
            rows,
        })
    }
}
