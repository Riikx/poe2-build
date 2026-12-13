//! Servidor HTTP mínimo (só std) para abrir o guia no celular pela rede local.
//! Desligado por padrão; uma thread bloqueada em accept() = 0% de CPU.

use crate::Core;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

pub struct Handle {
    parar: Arc<AtomicBool>,
    porta: u16,
    pub url: String,
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.parar.store(true, Ordering::Relaxed);
        // acorda o accept() para a thread terminar
        let _ = TcpStream::connect_timeout(
            &SocketAddr::from(([127, 0, 0, 1], self.porta)),
            Duration::from_millis(300),
        );
    }
}

/// IP da máquina na rede local (não envia nenhum pacote).
pub fn ip_local() -> String {
    UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("10.254.254.254:1")?;
            s.local_addr()
        })
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "127.0.0.1".into())
}

pub fn iniciar(app: AppHandle, core: Arc<Core>, porta: u16) -> std::io::Result<Handle> {
    let l = TcpListener::bind(("0.0.0.0", porta))?;
    let porta = l.local_addr()?.port();
    let parar = Arc::new(AtomicBool::new(false));
    let p2 = parar.clone();
    std::thread::Builder::new()
        .name("servidor-lan".into())
        .spawn(move || {
            for s in l.incoming() {
                if p2.load(Ordering::Relaxed) {
                    break;
                }
                if let Ok(s) = s {
                    let (app, core) = (app.clone(), core.clone());
                    std::thread::spawn(move || {
                        let _ = atender(s, &app, &core);
                    });
                }
            }
        })?;
    Ok(Handle {
        parar,
        porta,
        url: format!("http://{}:{}/", ip_local(), porta),
    })
}

fn responder(s: &mut TcpStream, cod: &str, tipo: &str, corpo: &[u8]) -> std::io::Result<()> {
    let cab = format!(
        "HTTP/1.1 {cod}\r\nContent-Type: {tipo}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n",
        corpo.len()
    );
    s.write_all(cab.as_bytes())?;
    s.write_all(corpo)
}

fn atender(mut s: TcpStream, app: &AppHandle, core: &Core) -> std::io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    let fim_cab = loop {
        let n = s.read(&mut tmp)?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break p + 4;
        }
        if buf.len() > 16 * 1024 {
            return responder(&mut s, "431 Too Large", "text/plain", b"");
        }
    };
    let cab = String::from_utf8_lossy(&buf[..fim_cab]).to_string();
    let mut linha = cab.lines().next().unwrap_or("").split_whitespace();
    let metodo = linha.next().unwrap_or("").to_string();
    let alvo = linha.next().unwrap_or("/").to_string();
    let (caminho, query) = alvo.split_once('?').unwrap_or((alvo.as_str(), ""));
    let tam: usize = cab
        .lines()
        .find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.eq_ignore_ascii_case("content-length").then(|| v.trim().parse().ok())?
        })
        .unwrap_or(0)
        .min(1024 * 1024);
    let mut corpo = buf[fim_cab..].to_vec();
    while corpo.len() < tam {
        let n = s.read(&mut tmp)?;
        if n == 0 {
            break;
        }
        corpo.extend_from_slice(&tmp[..n]);
    }

    let json = "application/json; charset=utf-8";
    match (metodo.as_str(), caminho) {
        ("GET", "/api/estado") => {
            let v = core.estado(false);
            responder(&mut s, "200 OK", json, v.to_string().as_bytes())
        }
        ("GET", "/api/area") => {
            let v = core.area.lock().unwrap().clone();
            responder(&mut s, "200 OK", json, v.to_string().as_bytes())
        }
        ("GET", "/api/build") => {
            let id = query
                .split('&')
                .find_map(|kv| kv.strip_prefix("id="))
                .unwrap_or("");
            match core.carregar_build(id) {
                Ok(t) => responder(&mut s, "200 OK", json, t.as_bytes()),
                Err(e) => responder(&mut s, "404 Not Found", "text/plain", e.as_bytes()),
            }
        }
        ("POST", "/api/progresso") => match serde_json::from_slice(&corpo) {
            Ok(v) => {
                core.salvar_progresso(&v);
                let _ = app.emit("progresso-externo", v);
                responder(&mut s, "200 OK", json, b"{}")
            }
            Err(_) => responder(&mut s, "400 Bad Request", "text/plain", b""),
        },
        ("GET", p) if p.starts_with("/icons/") => match core.icone(&p[7..]) {
            Some(b) => responder(&mut s, "200 OK", "image/webp", &b),
            None => responder(&mut s, "404 Not Found", "text/plain", b""),
        },
        ("GET", p) => {
            let nome = if p == "/" { "index.html" } else { p.trim_start_matches('/') };
            match app.asset_resolver().get(nome.to_string()) {
                Some(a) => {
                    let tipo = a.mime_type().to_string();
                    responder(&mut s, "200 OK", &tipo, a.bytes())
                }
                None => responder(&mut s, "404 Not Found", "text/plain", b""),
            }
        }
        _ => responder(&mut s, "405 Method Not Allowed", "text/plain", b""),
    }
}
