//! Ctrl+C no jogo -> seta de comparação colada no cursor.
//! - Evento do Windows (AddClipboardFormatListener): nenhum polling.
//! - Só lê o clipboard se a janela em foco for o PoE 2 (uma leitura por Ctrl+C seu).
//! - A seta é uma janela Win32 desenhada com GDI (sem WebView): não captura cliques,
//!   não ativa e não rouba o foco do jogo.
//! Uma thread com GetMessage bloqueado = 0% de CPU parado.

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Default)]
pub struct Conteudo {
    pub simbolo: String,
    pub cor: String, // verde, vermelho, cinza, laranja
    pub titulo: String,
    pub linhas: Vec<String>,
}

type Callback = Arc<dyn Fn(String) + Send + Sync>;

struct Estado {
    c: Conteudo,
    fixo: bool,
    ini: (i32, i32),
    prazo: Instant,
    ao_copiar: Option<Callback>,
}

static EST: OnceLock<Mutex<Estado>> = OnceLock::new();
static SETA: AtomicIsize = AtomicIsize::new(0);
/// Leitura do Ctrl+C ligada/desligada (⚙).
pub static ATIVO: AtomicBool = AtomicBool::new(true);

const WM_MOSTRAR: u32 = WM_APP + 1;
const WM_FIXAR: u32 = WM_APP + 2;
const WM_FECHAR: u32 = WM_APP + 3;
const TIMER: usize = 1;
const CF_UNICODETEXT: u32 = 13;

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn est() -> std::sync::MutexGuard<'static, Estado> {
    EST.get().expect("clip::iniciar").lock().unwrap()
}

pub fn iniciar(ao_copiar: impl Fn(String) + Send + Sync + 'static) {
    let _ = EST.set(Mutex::new(Estado {
        c: Conteudo::default(),
        fixo: false,
        ini: (0, 0),
        prazo: Instant::now(),
        ao_copiar: Some(Arc::new(ao_copiar)),
    }));
    std::thread::Builder::new()
        .name("clipboard".into())
        .spawn(|| unsafe {
            let inst = GetModuleHandleW(std::ptr::null());
            let c1 = w("Poe2BuildOuvinte");
            let c2 = w("Poe2BuildSeta");
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.hInstance = inst;
            wc.lpfnWndProc = Some(ouvinte_proc);
            wc.lpszClassName = c1.as_ptr();
            RegisterClassW(&wc);
            wc.lpfnWndProc = Some(seta_proc);
            wc.lpszClassName = c2.as_ptr();
            RegisterClassW(&wc);
            let ouv = CreateWindowExW(0, c1.as_ptr(), std::ptr::null(), 0, 0, 0, 0, 0, HWND_MESSAGE, std::ptr::null_mut(), inst, std::ptr::null());
            AddClipboardFormatListener(ouv);
            let titulo = w("");
            let seta = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
                c2.as_ptr(),
                titulo.as_ptr(),
                WS_POPUP,
                0, 0, 10, 10,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                inst,
                std::ptr::null(),
            );
            SetLayeredWindowAttributes(seta, 0, 238, LWA_ALPHA);
            SETA.store(seta as isize, Ordering::Relaxed);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        })
        .expect("thread do clipboard");
}

fn postar(m: u32) {
    let h = SETA.load(Ordering::Relaxed);
    if h != 0 {
        unsafe {
            PostMessageW(h as HWND, m, 0, 0);
        }
    }
}

/// Mostra a seta no cursor por `duracao`.
pub fn mostrar(c: Conteudo, duracao: Duration) {
    if EST.get().is_none() {
        return;
    }
    {
        let mut e = est();
        e.c = c;
        e.fixo = false;
        e.prazo = Instant::now() + duracao;
    }
    postar(WM_MOSTRAR);
}

pub fn fixar() {
    postar(WM_FIXAR);
}

pub fn fechar() {
    postar(WM_FECHAR);
}

fn texto_janela(h: HWND, classe: bool) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { if classe { GetClassNameW(h, b.as_mut_ptr(), 128) } else { GetWindowTextW(h, b.as_mut_ptr(), 128) } };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

/// A janela em foco é o PoE 2? (teste: POE2BUILD_QUALQUER_JANELA=1 aceita qualquer uma)
pub fn jogo_em_foco() -> bool {
    if std::env::var("POE2BUILD_QUALQUER_JANELA").is_ok() {
        return true;
    }
    let h = unsafe { GetForegroundWindow() };
    if h.is_null() {
        return false;
    }
    texto_janela(h, true) == "POEWindowClass" || texto_janela(h, false).starts_with("Path of Exile")
}

unsafe fn ler_clipboard(dono: HWND) -> Option<String> {
    let mut aberto = false;
    for _ in 0..5 {
        if OpenClipboard(dono) != 0 {
            aberto = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    if !aberto {
        return None;
    }
    let mut out = None;
    let h = GetClipboardData(CF_UNICODETEXT);
    if !h.is_null() {
        let p = GlobalLock(h) as *const u16;
        if !p.is_null() {
            let mut n = 0usize;
            while n < 65536 && *p.add(n) != 0 {
                n += 1;
            }
            out = Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, n)));
            GlobalUnlock(h);
        }
    }
    CloseClipboard();
    out
}

unsafe extern "system" fn ouvinte_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // Lê 60 ms depois do aviso (timer de disparo único): quem copiou termina de
    // escrever antes de abrirmos o clipboard, sem disputar com ele.
    const LER: usize = 7;
    if m == WM_CLIPBOARDUPDATE {
        if ATIVO.load(Ordering::Relaxed) && jogo_em_foco() {
            SetTimer(h, LER, 60, None);
        }
        return 0;
    }
    if m == WM_TIMER && wp == LER {
        KillTimer(h, LER);
        if ATIVO.load(Ordering::Relaxed) {
            if let Some(t) = ler_clipboard(h) {
                if crate::itens::parece_item(&t) {
                    let cb = est().ao_copiar.clone();
                    if let Some(cb) = cb {
                        cb(t);
                    }
                }
            }
        }
        return 0;
    }
    DefWindowProcW(h, m, wp, lp)
}

fn cor(nome: &str) -> u32 {
    // COLORREF = 0x00BBGGRR
    match nome {
        "verde" => 0x004F_D18F,
        "vermelho" => 0x004F_63E0,
        "laranja" => 0x0030_A0F0,
        _ => 0x007D_929B,
    }
}

unsafe fn fonte(px: i32, peso: i32, nome: &str) -> HFONT {
    let n = w(nome);
    CreateFontW(-px, 0, 0, 0, peso, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, n.as_ptr())
}

unsafe fn desenhar(h: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let dc = BeginPaint(h, &mut ps);
    let c = est().c.clone();
    let esc = GetDpiForWindow(h).max(96) as f32 / 96.0;
    let s = |v: i32| (v as f32 * esc).round() as i32;
    let mut r: RECT = std::mem::zeroed();
    GetClientRect(h, &mut r);
    let fundo = CreateSolidBrush(0x000E_1014);
    FillRect(dc, &r, fundo);
    DeleteObject(fundo as _);
    let borda = CreateSolidBrush(cor(&c.cor));
    for i in 0..s(2) {
        let rr = RECT { left: r.left + i, top: r.top + i, right: r.right - i, bottom: r.bottom - i };
        FrameRect(dc, &rr, borda);
    }
    DeleteObject(borda as _);
    SetBkMode(dc, TRANSPARENT as i32);

    let f1 = fonte(s(38), 800, "Segoe UI Symbol");
    let old = SelectObject(dc, f1 as _);
    SetTextColor(dc, cor(&c.cor));
    let mut rs = RECT { left: s(6), top: 0, right: s(50), bottom: r.bottom };
    let sim = w(&c.simbolo);
    DrawTextW(dc, sim.as_ptr(), -1, &mut rs, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

    let f2 = fonte(s(15), 600, "Segoe UI");
    SelectObject(dc, f2 as _);
    SetTextColor(dc, 0x007A_C7E6);
    let mut rt = RECT { left: s(56), top: s(8), right: r.right - s(8), bottom: s(28) };
    let t = w(&c.titulo);
    DrawTextW(dc, t.as_ptr(), -1, &mut rt, DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);

    let f3 = fonte(s(13), 400, "Segoe UI");
    SelectObject(dc, f3 as _);
    for (i, l) in c.linhas.iter().enumerate() {
        let cor_l = if l.starts_with('+') { 0x004F_D18F } else if l.starts_with('−') || l.starts_with('-') { 0x0070_80F0 } else if ["Falta", "Não", "Needs", "Not "].iter().any(|p| l.starts_with(p)) { 0x0030_A0F0 } else { 0x00B8_CFD8 };
        SetTextColor(dc, cor_l);
        let top = s(30 + 18 * i as i32);
        let mut rl = RECT { left: s(56), top, right: r.right - s(8), bottom: top + s(18) };
        let lw = w(l);
        DrawTextW(dc, lw.as_ptr(), -1, &mut rl, DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
    }
    SelectObject(dc, old);
    DeleteObject(f1 as _);
    DeleteObject(f2 as _);
    DeleteObject(f3 as _);
    EndPaint(h, &ps);
}

unsafe fn esconder(h: HWND) {
    KillTimer(h, TIMER);
    ShowWindow(h, SW_HIDE);
}

unsafe extern "system" fn seta_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_MOSTRAR => {
            let mut pt: POINT = std::mem::zeroed();
            GetCursorPos(&mut pt);
            let n = est().c.linhas.len() as i32;
            // escala do monitor onde está o cursor
            let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(mon, &mut mi);
            let esc = GetDpiForWindow(h).max(96) as f32 / 96.0;
            let s = |v: i32| (v as f32 * esc).round() as i32;
            let (lw, lh) = (s(300), s(40 + 18 * n.max(1)));
            let wa = mi.rcWork;
            let mut x = pt.x + s(22);
            let mut y = pt.y + s(18);
            if x + lw > wa.right {
                x = pt.x - lw - s(12);
            }
            if y + lh > wa.bottom {
                y = wa.bottom - lh;
            }
            x = x.max(wa.left);
            y = y.max(wa.top);
            est().ini = (pt.x, pt.y);
            SetWindowPos(h, HWND_TOPMOST, x, y, lw, lh, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            InvalidateRect(h, std::ptr::null(), 1);
            SetTimer(h, TIMER, 100, None); // só enquanto a seta está visível
            0
        }
        WM_TIMER => {
            let (fixo, prazo, ini) = {
                let e = est();
                (e.fixo, e.prazo, e.ini)
            };
            if fixo {
                KillTimer(h, TIMER);
                return 0;
            }
            let mut pt: POINT = std::mem::zeroed();
            GetCursorPos(&mut pt);
            let esc = GetDpiForWindow(h).max(96) as f32 / 96.0;
            let (dx, dy) = ((pt.x - ini.0) as f32, (pt.y - ini.1) as f32);
            if Instant::now() >= prazo || (dx * dx + dy * dy).sqrt() > 260.0 * esc {
                esconder(h);
            }
            0
        }
        WM_FIXAR => {
            est().fixo = true;
            KillTimer(h, TIMER);
            ShowWindow(h, SW_SHOWNOACTIVATE);
            0
        }
        WM_FECHAR => {
            est().fixo = false;
            esconder(h);
            0
        }
        WM_PAINT => {
            desenhar(h);
            0
        }
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
