//! Abas automáticas do overlay conforme o painel aberto no jogo.
//!
//! - Escuta as teclas dos painéis com um gancho de teclado de baixo nível: só observa,
//!   nunca bloqueia nem reenvia (sempre chama o próximo gancho) e ignora tudo fora do PoE 2.
//! - A cada tecla dessas (e Esc, espaço e clique fora do painel), tira UM print pequeno só da
//!   faixa do título do painel e compara com as imagens gravadas na calibração. Nunca em loop.
//! - O gancho de mouse só existe enquanto algum painel está aberto.
//!
//! A lógica (Detector, miniatura, comparação) é pura e testada; a parte Win32 fica no fim.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const PAINEIS: [&str; 3] = ["inventario", "gemas", "arvore"];
pub const VK_ESC: u32 = 0x1B;
pub const VK_ESPACO: u32 = 0x20;
/// Tamanho da miniatura da faixa do título (tons de cinza).
pub const MW: usize = 48;
pub const MH: usize = 6;
/// Diferença mínima entre aberto e fechado para a calibração valer.
const DIF_MINIMA: f64 = 8.0;

/// Atalhos padrão do PoE 2 1.0: Inventário I, Habilidades (gemas) G, Árvore passiva P.
pub fn tecla_padrao(p: &str) -> u32 {
    match p {
        "inventario" => 0x49,
        "gemas" => 0x47,
        "arvore" => 0x50,
        _ => 0,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ancora {
    Esquerda,
    Centro,
    Direita,
}
pub const ANCORAS: [Ancora; 3] = [Ancora::Esquerda, Ancora::Centro, Ancora::Direita];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Referencia {
    pub ancora: Ancora,
    pub aberto: Vec<u8>,
    pub fechado: Vec<u8>,
}

/// Faixa do título do painel (x, y, largura, altura) dentro da área cliente cw×ch.
/// Os painéis do PoE ocupam ~62% da altura em largura, colados à esquerda ou à direita;
/// a árvore passiva ocupa a tela toda (título no centro).
pub fn regiao(a: Ancora, cw: i32, ch: i32) -> (i32, i32, i32, i32) {
    let pw = ((ch as f64 * 0.62) as i32).min(cw / 2).max(MW as i32);
    let th = ((ch as f64 * 0.07) as i32).max(MH as i32);
    match a {
        Ancora::Esquerda => (0, 0, pw, th),
        Ancora::Direita => (cw - pw, 0, pw, th),
        Ancora::Centro => (cw / 2 - pw / 2, 0, pw, th),
    }
}

/// Reduz um trecho BGRA (largura `w`, de cima para baixo) para MW×MH tons de cinza (média por bloco).
pub fn miniatura(buf: &[u8], w: i32, x0: i32, y0: i32, rw: i32, rh: i32) -> Vec<u8> {
    let mut out = Vec::with_capacity(MW * MH);
    for by in 0..MH as i32 {
        for bx in 0..MW as i32 {
            let (xa, xb) = (x0 + bx * rw / MW as i32, x0 + ((bx + 1) * rw / MW as i32).max(bx * rw / MW as i32 + 1));
            let (ya, yb) = (y0 + by * rh / MH as i32, y0 + ((by + 1) * rh / MH as i32).max(by * rh / MH as i32 + 1));
            let (mut soma, mut n) = (0u64, 0u64);
            for y in ya..yb {
                for x in xa..xb {
                    let i = ((y * w + x) * 4) as usize;
                    if let Some(px) = buf.get(i..i + 3) {
                        // BGRA -> luminância
                        soma += (px[2] as u64 * 299 + px[1] as u64 * 587 + px[0] as u64 * 114) / 1000;
                        n += 1;
                    }
                }
            }
            out.push(if n == 0 { 0 } else { (soma / n) as u8 });
        }
    }
    out
}

/// Diferença média (0–255) entre duas miniaturas.
pub fn distancia(a: &[u8], b: &[u8]) -> f64 {
    if a.len() != b.len() || a.is_empty() {
        return 255.0;
    }
    a.iter().zip(b).map(|(x, y)| (*x as f64 - *y as f64).abs()).sum::<f64>() / a.len() as f64
}

pub fn parece_aberto(r: &Referencia, atual: &[u8]) -> bool {
    distancia(atual, &r.aberto) < distancia(atual, &r.fechado)
}

/// Escolhe a âncora que mais muda entre o painel aberto e fechado.
pub fn melhor_ancora(aberto: &HashMap<Ancora, Vec<u8>>, fechado: &HashMap<Ancora, Vec<u8>>) -> Option<Referencia> {
    ANCORAS
        .iter()
        .filter_map(|a| Some((*a, aberto.get(a)?, fechado.get(a)?)))
        .map(|(a, x, y)| (distancia(x, y), a, x, y))
        .filter(|(d, ..)| *d >= DIF_MINIMA)
        .max_by(|p, q| p.0.total_cmp(&q.0))
        .map(|(_, a, x, y)| Referencia { ancora: a, aberto: x.clone(), fechado: y.clone() })
}

#[derive(Clone, Debug, Default)]
pub struct Ajustes {
    pub teclas: HashMap<String, u32>,
    pub refs: HashMap<String, Referencia>,
}

impl Ajustes {
    /// Lê `config.paineis` ({teclas, refs}); teclas ausentes usam o padrão do jogo.
    pub fn de_json(v: &serde_json::Value) -> Ajustes {
        let mut a = Ajustes::default();
        for p in PAINEIS {
            let vk = v["teclas"][p].as_u64().map(|x| x as u32).unwrap_or_else(|| tecla_padrao(p));
            a.teclas.insert(p.to_string(), vk);
            if let Ok(r) = serde_json::from_value::<Referencia>(v["refs"][p].clone()) {
                if r.aberto.len() == MW * MH && r.fechado.len() == MW * MH {
                    a.refs.insert(p.to_string(), r);
                }
            }
        }
        a
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Entrada {
    Tecla(u32),
    /// Clique em coordenadas da área cliente do jogo.
    Clique(i32, i32),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Aviso {
    /// Painel que o overlay deve mostrar (None = voltar à aba anterior).
    Painel(Option<String>),
    Calibracao { painel: String, etapa: u8, ok: bool, msg: String, refe: Option<Referencia> },
}

#[derive(Default)]
pub struct Detector {
    pub aj: Ajustes,
    abertos: Vec<String>, // em ordem de abertura: o último é o mostrado
    calib: Option<(String, Option<HashMap<Ancora, Vec<u8>>>)>,
}

impl Detector {
    pub fn new(aj: Ajustes) -> Self {
        Detector { aj, ..Default::default() }
    }

    pub fn painel_da_tecla(&self, vk: u32) -> Option<String> {
        PAINEIS.iter().find(|p| self.aj.teclas.get(**p) == Some(&vk)).map(|p| p.to_string())
    }

    pub fn teclas_observadas(&self) -> HashSet<u32> {
        let mut s: HashSet<u32> = self.aj.teclas.values().copied().filter(|v| *v != 0).collect();
        s.insert(VK_ESC);
        s.insert(VK_ESPACO);
        s
    }

    #[allow(dead_code)]
    pub fn abertos(&self) -> &[String] {
        &self.abertos
    }

    pub fn mostrado(&self) -> Option<String> {
        self.abertos.last().cloned()
    }

    pub fn calibrar(&mut self, painel: &str) {
        self.calib = Some((painel.to_string(), None));
    }

    pub fn cancelar_calibracao(&mut self) {
        self.calib = None;
    }

    /// Algum painel aberto ocupa só um lado? (aí vale escutar cliques fora dele)
    pub fn quer_mouse(&self) -> bool {
        self.abertos.iter().any(|p| self.aj.refs.get(p).is_some_and(|r| r.ancora != Ancora::Centro))
    }

    fn dentro(&self, p: &str, x: i32, cw: i32, ch: i32) -> bool {
        match self.aj.refs.get(p) {
            Some(r) if r.ancora != Ancora::Centro => {
                let (rx, _, rw, _) = regiao(r.ancora, cw, ch);
                x >= rx && x < rx + rw
            }
            _ => true, // sem calibração (ou tela cheia): considera dentro
        }
    }

    /// Quais faixas precisam de print para esta entrada (vazio = decide sem print).
    pub fn precisa(&self, e: &Entrada, cw: i32, ch: i32) -> Vec<Ancora> {
        if let (Some((p, _)), Entrada::Tecla(vk)) = (&self.calib, e) {
            if self.painel_da_tecla(*vk).as_deref() == Some(p.as_str()) {
                return ANCORAS.to_vec();
            }
        }
        let mut v: Vec<Ancora> = Vec::new();
        let mut add = |a: Ancora| {
            if !v.contains(&a) {
                v.push(a)
            }
        };
        match e {
            Entrada::Tecla(vk) if self.painel_da_tecla(*vk).is_some() => {
                // a tecla de um painel pode abrir esse e fechar outro: confere todos os calibrados
                for r in self.aj.refs.values() {
                    add(r.ancora);
                }
            }
            Entrada::Tecla(_) => {
                for p in &self.abertos {
                    if let Some(r) = self.aj.refs.get(p) {
                        add(r.ancora);
                    }
                }
            }
            Entrada::Clique(x, _) => {
                if !self.abertos.is_empty() && self.abertos.iter().all(|p| !self.dentro(p, *x, cw, ch)) {
                    for p in &self.abertos {
                        if let Some(r) = self.aj.refs.get(p) {
                            add(r.ancora);
                        }
                    }
                }
            }
        }
        v
    }

    fn definir(&mut self, p: &str, aberto: bool) {
        let ja = self.abertos.iter().any(|x| x == p);
        if aberto && !ja {
            self.abertos.push(p.to_string());
        } else if !aberto && ja {
            self.abertos.retain(|x| x != p);
        }
    }

    /// Aplica a entrada com os prints pedidos em `precisa` e diz o que mudou.
    pub fn tratar(&mut self, e: &Entrada, fotos: &HashMap<Ancora, Vec<u8>>) -> Vec<Aviso> {
        let antes = self.mostrado();
        let mut av = Vec::new();
        let tecla_painel = match e {
            Entrada::Tecla(vk) => self.painel_da_tecla(*vk),
            _ => None,
        };

        // calibração: 1º toque = aberto, 2º toque = fechado
        if let (Some((p, guardado)), Some(tp)) = (self.calib.clone(), tecla_painel.clone()) {
            if p == tp && fotos.len() == ANCORAS.len() {
                match guardado {
                    None => {
                        self.calib = Some((p.clone(), Some(fotos.clone())));
                        self.definir(&p, true);
                        av.push(Aviso::Calibracao { painel: p, etapa: 1, ok: true, msg: "Painel aberto gravado. Agora aperte a tecla de novo para fechar.".into(), refe: None });
                    }
                    Some(aberto) => {
                        self.calib = None;
                        self.definir(&p, false);
                        match melhor_ancora(&aberto, fotos) {
                            Some(r) => {
                                self.aj.refs.insert(p.clone(), r.clone());
                                let lado = match r.ancora {
                                    Ancora::Esquerda => "lado esquerdo",
                                    Ancora::Centro => "centro",
                                    Ancora::Direita => "lado direito",
                                };
                                av.push(Aviso::Calibracao { painel: p, etapa: 2, ok: true, msg: format!("Calibrado (título no {lado})."), refe: Some(r) });
                            }
                            None => av.push(Aviso::Calibracao {
                                painel: p,
                                etapa: 2,
                                ok: false,
                                msg: "Não vi diferença entre aberto e fechado. Tente de novo, com o painel fechado antes de começar e o overlay longe do topo da tela.".into(),
                                refe: None,
                            }),
                        }
                    }
                }
                if self.mostrado() != antes {
                    av.push(Aviso::Painel(self.mostrado()));
                }
                return av;
            }
        }

        // painéis calibrados: a imagem decide
        let calibrados: Vec<(String, Referencia)> = self.aj.refs.iter().map(|(k, r)| (k.clone(), r.clone())).collect();
        for (p, r) in &calibrados {
            if let Some(f) = fotos.get(&r.ancora) {
                self.definir(p, parece_aberto(r, f));
            }
        }
        // sem calibração: a tecla alterna, Esc fecha; espaço e clique não mudam nada
        match (e, &tecla_painel) {
            (Entrada::Tecla(_), Some(p)) if !self.aj.refs.contains_key(p) => {
                let ja = self.abertos.contains(p);
                self.definir(p, !ja);
            }
            (Entrada::Tecla(VK_ESC), _) => {
                let sem: Vec<String> = self.abertos.iter().filter(|p| !self.aj.refs.contains_key(*p)).cloned().collect();
                for p in sem {
                    self.definir(&p, false);
                }
            }
            _ => {}
        }
        if self.mostrado() != antes {
            av.push(Aviso::Painel(self.mostrado()));
        }
        av
    }
}

/// Filtro do gancho de teclado (puro): devolve true quando a tecla deve gerar uma leitura.
/// Ignora repetição de tecla segurada, combinações com Ctrl/Alt e teclas fora do jogo.
pub fn filtrar(
    tipo: u32,
    vk: u32,
    pressionadas: &mut HashSet<u32>,
    observadas: &HashSet<u32>,
    com_modificador: bool,
    jogo_em_foco: impl Fn() -> bool,
) -> bool {
    const WM_KEYDOWN: u32 = 0x100;
    const WM_KEYUP: u32 = 0x101;
    const WM_SYSKEYDOWN: u32 = 0x104;
    const WM_SYSKEYUP: u32 = 0x105;
    match tipo {
        WM_KEYUP | WM_SYSKEYUP => {
            pressionadas.remove(&vk);
            false
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            if !pressionadas.insert(vk) {
                return false; // repetição automática
            }
            observadas.contains(&vk) && !com_modificador && jogo_em_foco()
        }
        _ => false,
    }
}

// ====================================================================== Win32

#[cfg(windows)]
pub use win::{calibrar, cancelar_calibracao, configurar, iniciar};

#[cfg(windows)]
mod win {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::sync::mpsc::{channel, Receiver, Sender};
    use std::sync::{Mutex, OnceLock};
    use std::time::Duration;
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, ScreenToClient};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    enum Msg {
        Entrada(Entrada, POINT),
        Ajustes(Ajustes),
        Calibrar(String),
        Cancelar,
    }

    const MOUSE_LIGA: u32 = WM_APP + 1;
    const MOUSE_DESLIGA: u32 = WM_APP + 2;
    const SAIR: u32 = WM_APP + 3;

    static TX: OnceLock<Mutex<Sender<Msg>>> = OnceLock::new();
    static ATIVO: AtomicBool = AtomicBool::new(false);
    static FIO_GANCHO: AtomicU32 = AtomicU32::new(0);
    static OBSERVADAS: Mutex<Option<HashSet<u32>>> = Mutex::new(None);
    static PRESSIONADAS: Mutex<Option<HashSet<u32>>> = Mutex::new(None);
    static GANCHO_MOUSE: Mutex<isize> = Mutex::new(0);

    fn enviar(m: Msg) {
        if let Some(tx) = TX.get() {
            let _ = tx.lock().unwrap().send(m);
        }
    }

    /// Janela do jogo, se for a que está em foco.
    fn jogo_em_foco() -> Option<HWND> {
        crate::clip::jogo_em_foco().then(|| unsafe { GetForegroundWindow() }).filter(|h| !h.is_null())
    }

    fn modificador() -> bool {
        unsafe { (GetAsyncKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0 || (GetAsyncKeyState(VK_MENU as i32) as u16 & 0x8000) != 0 }
    }

    unsafe extern "system" fn teclado(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if code == HC_ACTION as i32 && ATIVO.load(Ordering::Relaxed) {
            let k = &*(lp as *const KBDLLHOOKSTRUCT);
            let ok = {
                let obs = OBSERVADAS.lock().unwrap();
                let mut pr = PRESSIONADAS.lock().unwrap();
                match (obs.as_ref(), pr.as_mut()) {
                    (Some(o), Some(p)) => filtrar(wp as u32, k.vkCode, p, o, modificador(), || jogo_em_foco().is_some()),
                    _ => false,
                }
            };
            if ok {
                enviar(Msg::Entrada(Entrada::Tecla(k.vkCode), POINT { x: 0, y: 0 }));
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, wp, lp) // nunca bloqueia
    }

    unsafe extern "system" fn mouse(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if code == HC_ACTION as i32 && ATIVO.load(Ordering::Relaxed) && (wp as u32 == WM_LBUTTONDOWN || wp as u32 == WM_RBUTTONDOWN) {
            let m = &*(lp as *const MSLLHOOKSTRUCT);
            if jogo_em_foco().is_some() {
                enviar(Msg::Entrada(Entrada::Clique(0, 0), m.pt));
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, wp, lp)
    }

    /// Fio dos ganchos: só um laço de mensagens (parado, sem CPU, até chegar entrada).
    fn fio_gancho() {
        unsafe {
            FIO_GANCHO.store(GetCurrentThreadId(), Ordering::SeqCst);
            let inst = GetModuleHandleW(std::ptr::null());
            let g = SetWindowsHookExW(WH_KEYBOARD_LL, Some(teclado), inst, 0);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                let mut gm = GANCHO_MOUSE.lock().unwrap();
                match msg.message {
                    MOUSE_LIGA if *gm == 0 => *gm = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), inst, 0) as isize,
                    MOUSE_DESLIGA if *gm != 0 => {
                        UnhookWindowsHookEx(*gm as HHOOK);
                        *gm = 0;
                    }
                    SAIR => break,
                    _ => {}
                }
            }
            let mut gm = GANCHO_MOUSE.lock().unwrap();
            if *gm != 0 {
                UnhookWindowsHookEx(*gm as HHOOK);
                *gm = 0;
            }
            if !g.is_null() {
                UnhookWindowsHookEx(g);
            }
            FIO_GANCHO.store(0, Ordering::SeqCst);
        }
    }

    fn postar(m: u32) {
        let id = FIO_GANCHO.load(Ordering::SeqCst);
        if id != 0 {
            unsafe { PostThreadMessageW(id, m, 0, 0) };
        }
    }

    /// Prints das faixas pedidas, já reduzidos a miniaturas.
    fn fotografar(h: HWND, ancoras: &[Ancora]) -> (HashMap<Ancora, Vec<u8>>, i32, i32) {
        let mut out = HashMap::new();
        unsafe {
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(h, &mut rc);
            let mut pt = POINT { x: 0, y: 0 };
            ClientToScreen(h, &mut pt);
            let (cw, ch) = (rc.right - rc.left, rc.bottom - rc.top);
            if cw < 200 || ch < 200 {
                return (out, cw, ch);
            }
            for a in ancoras {
                let (x, y, w, hh) = regiao(*a, cw, ch);
                if let Ok(buf) = crate::ocr::capturar_tela(pt.x + x, pt.y + y, w, hh) {
                    out.insert(*a, miniatura(&buf, w, 0, 0, w, hh));
                }
            }
            (out, cw, ch)
        }
    }

    fn fio_trabalho(rx: Receiver<Msg>, ao_aviso: Box<dyn Fn(Aviso) + Send>) {
        let mut d = Detector::default();
        while let Ok(m) = rx.recv() {
            let mut entradas = Vec::new();
            match m {
                Msg::Ajustes(a) => {
                    d.aj = a;
                    *OBSERVADAS.lock().unwrap() = Some(d.teclas_observadas());
                }
                Msg::Calibrar(p) => d.calibrar(&p),
                Msg::Cancelar => d.cancelar_calibracao(),
                Msg::Entrada(e, pt) => entradas.push((e, pt)),
            }
            if entradas.is_empty() {
                continue;
            }
            // espera o painel aparecer e junta o que chegou nesse meio-tempo (um print só)
            std::thread::sleep(Duration::from_millis(150));
            while let Ok(m) = rx.try_recv() {
                match m {
                    Msg::Entrada(e, pt) => entradas.push((e, pt)),
                    Msg::Ajustes(a) => d.aj = a,
                    Msg::Calibrar(p) => d.calibrar(&p),
                    Msg::Cancelar => d.cancelar_calibracao(),
                }
            }
            let Some(h) = jogo_em_foco() else { continue };
            let mut rc: RECT = unsafe { std::mem::zeroed() };
            unsafe { GetClientRect(h, &mut rc) };
            let (cw, ch) = (rc.right - rc.left, rc.bottom - rc.top);
            // a última tecla vale (com as anteriores já refletidas na tela)
            let (e, pt) = *entradas.iter().rev().find(|(e, _)| matches!(e, Entrada::Tecla(_))).unwrap_or(entradas.last().unwrap());
            let e = match e {
                Entrada::Clique(..) => {
                    let mut p = pt;
                    unsafe { ScreenToClient(h, &mut p) };
                    Entrada::Clique(p.x, p.y)
                }
                t => t,
            };
            let ancoras = d.precisa(&e, cw, ch);
            let (fotos, _, _) = if ancoras.is_empty() { (HashMap::new(), cw, ch) } else { fotografar(h, &ancoras) };
            for a in d.tratar(&e, &fotos) {
                ao_aviso(a);
            }
            postar(if d.quer_mouse() { MOUSE_LIGA } else { MOUSE_DESLIGA });
        }
    }

    /// Liga o fio de trabalho (uma vez). Os ganchos só entram com `configurar(true, …)`.
    pub fn iniciar(ao_aviso: impl Fn(Aviso) + Send + 'static) {
        if TX.get().is_some() {
            return;
        }
        let (tx, rx) = channel();
        let _ = TX.set(Mutex::new(tx));
        *PRESSIONADAS.lock().unwrap() = Some(HashSet::new());
        std::thread::Builder::new().name("paineis".into()).spawn(move || fio_trabalho(rx, Box::new(ao_aviso))).expect("fio paineis");
    }

    /// Liga/desliga a escuta e troca teclas/calibração.
    pub fn configurar(ligado: bool, aj: Ajustes) {
        *OBSERVADAS.lock().unwrap() = Some({
            let d = Detector::new(aj.clone());
            d.teclas_observadas()
        });
        enviar(Msg::Ajustes(aj));
        ATIVO.store(ligado, Ordering::SeqCst);
        let rodando = FIO_GANCHO.load(Ordering::SeqCst) != 0;
        if ligado && !rodando {
            std::thread::Builder::new().name("paineis-gancho".into()).spawn(fio_gancho).expect("fio gancho");
        } else if !ligado && rodando {
            postar(SAIR);
        }
    }

    pub fn calibrar(painel: &str) {
        enviar(Msg::Calibrar(painel.to_string()));
    }

    pub fn cancelar_calibracao() {
        enviar(Msg::Cancelar);
    }

    #[cfg(test)]
    mod testes_win {
        use super::*;

        /// O Windows aceita o gancho de teclado (e o de mouse) deste processo; remove na hora.
        #[test]
        fn ganchos_instalam_e_saem() {
            unsafe {
                let inst = GetModuleHandleW(std::ptr::null());
                let k = SetWindowsHookExW(WH_KEYBOARD_LL, Some(teclado), inst, 0);
                assert!(!k.is_null(), "gancho de teclado recusado");
                let m = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), inst, 0);
                assert!(!m.is_null(), "gancho de mouse recusado");
                assert!(UnhookWindowsHookEx(m) != 0 && UnhookWindowsHookEx(k) != 0);
            }
        }
    }
}

// ====================================================================== testes

#[cfg(test)]
mod testes {
    use super::*;

    fn aj_padrao() -> Ajustes {
        Ajustes::de_json(&serde_json::json!({}))
    }

    fn img(v: u8) -> Vec<u8> {
        vec![v; MW * MH]
    }

    #[test]
    fn teclas_padrao_do_jogo() {
        let a = aj_padrao();
        assert_eq!(a.teclas["inventario"], 'I' as u32);
        assert_eq!(a.teclas["gemas"], 'G' as u32);
        assert_eq!(a.teclas["arvore"], 'P' as u32);
        let b = Ajustes::de_json(&serde_json::json!({"teclas": {"inventario": 0x42}}));
        assert_eq!(b.teclas["inventario"], 'B' as u32);
    }

    #[test]
    fn filtro_ignora_repeticao_modificador_e_fora_do_jogo() {
        let obs: HashSet<u32> = Detector::new(aj_padrao()).teclas_observadas();
        let mut pr = HashSet::new();
        let i = 'I' as u32;
        assert!(filtrar(0x100, i, &mut pr, &obs, false, || true));
        assert!(!filtrar(0x100, i, &mut pr, &obs, false, || true), "repetição de tecla segurada");
        assert!(!filtrar(0x101, i, &mut pr, &obs, false, || true));
        assert!(filtrar(0x100, i, &mut pr, &obs, false, || true), "soltou e apertou de novo");
        filtrar(0x101, i, &mut pr, &obs, false, || true);
        assert!(!filtrar(0x100, i, &mut pr, &obs, true, || true), "Ctrl+I não é o inventário");
        filtrar(0x101, i, &mut pr, &obs, false, || true);
        assert!(!filtrar(0x100, i, &mut pr, &obs, false, || false), "fora do jogo");
        filtrar(0x101, i, &mut pr, &obs, false, || true);
        assert!(!filtrar(0x100, 'Q' as u32, &mut pr, &obs, false, || true), "tecla que não interessa");
        assert!(filtrar(0x100, VK_ESC, &mut pr, &obs, false, || true));
    }

    #[test]
    fn sem_calibracao_a_tecla_alterna_e_esc_fecha() {
        let mut d = Detector::new(aj_padrao());
        let i = Entrada::Tecla('I' as u32);
        assert!(d.precisa(&i, 1920, 1080).is_empty(), "sem calibração não tira print");
        assert_eq!(d.tratar(&i, &HashMap::new()), vec![Aviso::Painel(Some("inventario".into()))]);
        assert_eq!(d.tratar(&Entrada::Tecla('P' as u32), &HashMap::new()), vec![Aviso::Painel(Some("arvore".into()))]);
        assert_eq!(d.tratar(&Entrada::Tecla('P' as u32), &HashMap::new()), vec![Aviso::Painel(Some("inventario".into()))]);
        assert!(d.tratar(&Entrada::Tecla(VK_ESPACO), &HashMap::new()).is_empty(), "espaço sem calibração não muda");
        assert_eq!(d.tratar(&Entrada::Tecla(VK_ESC), &HashMap::new()), vec![Aviso::Painel(None)]);
    }

    #[test]
    fn calibrado_a_imagem_decide() {
        let mut d = Detector::new(aj_padrao());
        d.calibrar("inventario");
        let i = Entrada::Tecla('I' as u32);
        assert_eq!(d.precisa(&i, 1920, 1080).len(), 3, "na calibração fotografa as três faixas");
        let fotos = |dir: u8| HashMap::from([(Ancora::Esquerda, img(20)), (Ancora::Centro, img(20)), (Ancora::Direita, img(dir))]);
        let a = d.tratar(&i, &fotos(200));
        assert!(matches!(&a[0], Aviso::Calibracao { etapa: 1, ok: true, .. }));
        let a = d.tratar(&i, &fotos(20));
        let Aviso::Calibracao { etapa: 2, ok: true, refe: Some(r), .. } = &a[0] else { panic!("{a:?}") };
        assert_eq!(r.ancora, Ancora::Direita);
        assert!(d.abertos().is_empty());

        // a tecla abre, mas a imagem diz "fechado" (ex.: o jogo estava num menu): continua fechado
        assert_eq!(d.precisa(&i, 1920, 1080), vec![Ancora::Direita]);
        assert!(d.tratar(&i, &HashMap::from([(Ancora::Direita, img(25))])).is_empty());
        assert_eq!(d.tratar(&i, &HashMap::from([(Ancora::Direita, img(190))])), vec![Aviso::Painel(Some("inventario".into()))]);
        assert!(d.quer_mouse());
        // clique dentro do painel (lado direito): não fotografa
        assert!(d.precisa(&Entrada::Clique(1800, 500), 1920, 1080).is_empty());
        // clique fora: confere
        assert_eq!(d.precisa(&Entrada::Clique(300, 500), 1920, 1080), vec![Ancora::Direita]);
        assert_eq!(d.tratar(&Entrada::Clique(300, 500), &HashMap::from([(Ancora::Direita, img(22))])), vec![Aviso::Painel(None)]);
        assert!(!d.quer_mouse(), "sem painel aberto, sem gancho de mouse");
    }

    #[test]
    fn calibracao_sem_diferenca_falha() {
        let mut d = Detector::new(aj_padrao());
        d.calibrar("gemas");
        let g = Entrada::Tecla('G' as u32);
        let f = HashMap::from([(Ancora::Esquerda, img(50)), (Ancora::Centro, img(50)), (Ancora::Direita, img(50))]);
        d.tratar(&g, &f);
        let a = d.tratar(&g, &f);
        assert!(matches!(&a[0], Aviso::Calibracao { ok: false, .. }));
        assert!(!d.aj.refs.contains_key("gemas"));
    }

    #[test]
    fn miniatura_media_por_bloco() {
        // 96×12 BGRA: metade esquerda preta, direita branca
        let (w, h) = (96, 12);
        let mut buf = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in w / 2..w {
                let i = (y * w + x) * 4;
                buf[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        let m = miniatura(&buf, w as i32, 0, 0, w as i32, h as i32);
        assert_eq!(m.len(), MW * MH);
        assert_eq!(m[0], 0);
        assert_eq!(m[MW - 1], 255);
        assert!(distancia(&m, &img(0)) > 100.0);
    }

    #[test]
    fn regioes_dentro_da_tela() {
        for (cw, ch) in [(1920, 1080), (2560, 1080), (1280, 1024), (800, 600)] {
            for a in ANCORAS {
                let (x, y, w, h) = regiao(a, cw, ch);
                assert!(x >= 0 && y == 0 && x + w <= cw && h > 0 && h < ch / 10, "{a:?} {cw}x{ch}");
            }
        }
    }

    /// Janela falsa no lugar do jogo: desenha (ou não) o título do inventário no canto
    /// superior direito; as "teclas" passam pelo mesmo filtro do gancho e os prints são
    /// tirados da janela de verdade (PrintWindow, fora da tela para não atrapalhar).
    #[cfg(windows)]
    #[test]
    fn janela_falsa_com_teclas_e_titulo_do_painel() {
        use std::sync::atomic::{AtomicBool, Ordering};
        use windows_sys::Win32::Foundation::*;
        use windows_sys::Win32::Graphics::Gdi::*;
        use windows_sys::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::WindowsAndMessaging::*;

        static ABERTO: AtomicBool = AtomicBool::new(false);
        const CW: i32 = 1280;
        const CH: i32 = 720;

        unsafe fn desenhar(dc: HDC) {
            let fundo = CreateSolidBrush(0x00102030);
            let rc = RECT { left: 0, top: 0, right: CW, bottom: CH };
            FillRect(dc, &rc, fundo);
            DeleteObject(fundo as _);
            if ABERTO.load(Ordering::SeqCst) {
                let (x, _, w, h) = regiao(Ancora::Direita, CW, CH);
                let painel = CreateSolidBrush(0x00203a4a);
                let r = RECT { left: x, top: 0, right: x + w, bottom: CH };
                FillRect(dc, &r, painel);
                DeleteObject(painel as _);
                SetBkMode(dc, TRANSPARENT as _);
                SetTextColor(dc, 0x0080d0e0);
                let t: Vec<u16> = "INVENTÁRIO".encode_utf16().collect();
                let mut tr = RECT { left: x, top: 0, right: x + w, bottom: h };
                DrawTextW(dc, t.as_ptr(), t.len() as i32, &mut tr, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            }
        }
        unsafe extern "system" fn proc_(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            match m {
                WM_PAINT => {
                    let mut ps: PAINTSTRUCT = std::mem::zeroed();
                    let dc = BeginPaint(h, &mut ps);
                    desenhar(dc);
                    EndPaint(h, &ps);
                    0
                }
                WM_PRINTCLIENT => {
                    desenhar(wp as HDC);
                    0
                }
                _ => DefWindowProcW(h, m, wp, lp),
            }
        }

        unsafe {
            let inst = GetModuleHandleW(std::ptr::null());
            let classe: Vec<u16> = "JogoFalsoPoe2Build\0".encode_utf16().collect();
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.lpfnWndProc = Some(proc_);
            wc.hInstance = inst;
            wc.lpszClassName = classe.as_ptr();
            RegisterClassW(&wc);
            let titulo: Vec<u16> = "Path of Exile 2 (falso)\0".encode_utf16().collect();
            let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, classe.as_ptr(), titulo.as_ptr(), WS_POPUP, -4000, -4000, CW, CH, std::ptr::null_mut(), std::ptr::null_mut(), inst, std::ptr::null());
            assert!(!h.is_null());
            ShowWindow(h, SW_SHOWNOACTIVATE); // fora da tela e sem foco: o jogo de verdade não percebe

            // print de uma faixa da janela falsa (mesma miniatura do app)
            let foto = |ancoras: &[Ancora]| -> HashMap<Ancora, Vec<u8>> {
                let tela = GetDC(std::ptr::null_mut());
                let mem = CreateCompatibleDC(tela);
                let bmp = CreateCompatibleBitmap(tela, CW, CH);
                let old = SelectObject(mem, bmp as _);
                PrintWindow(h, mem, 1 as PRINT_WINDOW_FLAGS); // PW_CLIENTONLY
                let mut bi: BITMAPINFO = std::mem::zeroed();
                bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
                bi.bmiHeader.biWidth = CW;
                bi.bmiHeader.biHeight = -CH;
                bi.bmiHeader.biPlanes = 1;
                bi.bmiHeader.biBitCount = 32;
                bi.bmiHeader.biCompression = BI_RGB;
                let mut buf = vec![0u8; (CW * CH * 4) as usize];
                GetDIBits(mem, bmp, 0, CH as u32, buf.as_mut_ptr() as _, &mut bi, DIB_RGB_COLORS);
                SelectObject(mem, old);
                DeleteObject(bmp as _);
                DeleteDC(mem);
                ReleaseDC(std::ptr::null_mut(), tela);
                ancoras
                    .iter()
                    .map(|a| {
                        let (x, y, w, hh) = regiao(*a, CW, CH);
                        (*a, miniatura(&buf, CW, x, y, w, hh))
                    })
                    .collect()
            };

            let mut d = Detector::new(aj_padrao());
            let obs = d.teclas_observadas();
            let mut pr = HashSet::new();
            // "aperta" uma tecla: passa pelo filtro do gancho; o jogo reage; o app tira o print
            let mut apertar = |d: &mut Detector, vk: u32, jogo_abre: Option<bool>| -> Vec<Aviso> {
                let passou = filtrar(0x100, vk, &mut pr, &obs, false, || true);
                filtrar(0x101, vk, &mut pr, &obs, false, || true);
                if !passou {
                    return vec![];
                }
                if let Some(a) = jogo_abre {
                    ABERTO.store(a, Ordering::SeqCst);
                }
                let e = Entrada::Tecla(vk);
                let anc = d.precisa(&e, CW, CH);
                let f = if anc.is_empty() { HashMap::new() } else { foto(&anc) };
                d.tratar(&e, &f)
            };
            let i = 'I' as u32;

            // calibração: abre, fecha
            d.calibrar("inventario");
            assert!(matches!(apertar(&mut d, i, Some(true)).first(), Some(Aviso::Calibracao { etapa: 1, ok: true, .. })));
            let a = apertar(&mut d, i, Some(false));
            assert!(matches!(a.first(), Some(Aviso::Calibracao { etapa: 2, ok: true, refe: Some(Referencia { ancora: Ancora::Direita, .. }), .. })), "{a:?}");

            // uso normal
            assert_eq!(apertar(&mut d, i, Some(true)), vec![Aviso::Painel(Some("inventario".into()))]);
            assert!(apertar(&mut d, VK_ESPACO, None).is_empty(), "espaço com o painel ainda aberto");
            assert_eq!(apertar(&mut d, VK_ESC, Some(false)), vec![Aviso::Painel(None)]);
            // a tecla foi apertada, mas o painel não abriu (ex.: chat aberto): nada muda
            assert!(apertar(&mut d, i, None).is_empty());
            DestroyWindow(h);
        }
    }
}
