//! Ctrl+C no jogo -> seta de comparação colada no cursor.
//! - Evento do Windows (AddClipboardFormatListener): nenhum polling.
//! - Só lê o clipboard se a janela em foco for o PoE 2 (uma leitura por Ctrl+C seu).
//! - A seta é uma janela Win32 desenhada com GDI (sem WebView): não captura cliques,
//!   não ativa e não rouba o foco do jogo.
//! Uma thread com GetMessage bloqueado = 0% de CPU parado.

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU8, Ordering};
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
/// Aparência (⚙ → Overlay): opacidade do fundo 0–100 e do texto/símbolo 60–100.
static FUNDO: AtomicU8 = AtomicU8::new(88);
static TEXTO: AtomicU8 = AtomicU8::new(100);

const WM_MOSTRAR: u32 = WM_APP + 1;
const WM_FIXAR: u32 = WM_APP + 2;
const WM_FECHAR: u32 = WM_APP + 3;
const WM_REDESENHAR: u32 = WM_APP + 4;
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

/// Fundo (0–100) e texto (60–100) da seta, como no overlay. Redesenha se estiver à vista.
pub fn aparencia(fundo: u8, texto: u8) {
    FUNDO.store(fundo.min(100), Ordering::Relaxed);
    TEXTO.store(texto.clamp(60, 100), Ordering::Relaxed);
    postar(WM_REDESENHAR);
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
    CreateFontW(-px, 0, 0, 0, peso, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, ANTIALIASED_QUALITY as u32, 0, n.as_ptr())
}

const COR_FUNDO: u32 = 0x000E_1014; // COLORREF (BGR)

/// Alfa por pixel: o fundo usa a opacidade "Fundo"; texto, símbolo e borda usam "Texto e ícones".
/// O GDI desenha num bitmap de 32 bits sobre a cor de fundo; o que não é a cor de fundo é conteúdo.
pub fn alfa_pixels(px: &mut [u8], fundo: u8, texto: u8) {
    let af = (fundo.min(100) as u32 * 255 + 50) / 100;
    let at = (texto.clamp(60, 100) as u32 * 255 + 50) / 100;
    let (fb, fg, fr) = ((COR_FUNDO >> 16) as u8, (COR_FUNDO >> 8) as u8, COR_FUNDO as u8);
    for p in px.chunks_exact_mut(4) {
        let a = if p[0] == fb && p[1] == fg && p[2] == fr { af } else { at };
        // UpdateLayeredWindow pede cor pré-multiplicada pelo alfa
        p[0] = (p[0] as u32 * a / 255) as u8;
        p[1] = (p[1] as u32 * a / 255) as u8;
        p[2] = (p[2] as u32 * a / 255) as u8;
        p[3] = a as u8;
    }
}

/// Desenha a seta em (x, y, lw, lh) e atualiza a janela em camadas (sem WM_PAINT).
unsafe fn desenhar(h: HWND, x: i32, y: i32, lw: i32, lh: i32) {
    let tela = GetDC(std::ptr::null_mut());
    let dc = CreateCompatibleDC(tela);
    let mut bi: BITMAPINFO = std::mem::zeroed();
    bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bi.bmiHeader.biWidth = lw;
    bi.bmiHeader.biHeight = -lh; // de cima para baixo
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    bi.bmiHeader.biCompression = BI_RGB;
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
    if bmp.is_null() || bits.is_null() {
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), tela);
        return;
    }
    let bmp_ant = SelectObject(dc, bmp as _);
    let (fundo_pct, texto_pct) = (FUNDO.load(Ordering::Relaxed), TEXTO.load(Ordering::Relaxed));
    let contorno = fundo_pct < 60;
    let c = est().c.clone();
    let esc = GetDpiForWindow(h).max(96) as f32 / 96.0;
    let s = |v: i32| (v as f32 * esc).round() as i32;
    let r = RECT { left: 0, top: 0, right: lw, bottom: lh };
    let fundo = CreateSolidBrush(COR_FUNDO);
    FillRect(dc, &r, fundo);
    DeleteObject(fundo as _);
    let borda = CreateSolidBrush(cor(&c.cor));
    for i in 0..s(2) {
        let rr = RECT { left: r.left + i, top: r.top + i, right: r.right - i, bottom: r.bottom - i };
        FrameRect(dc, &rr, borda);
    }
    DeleteObject(borda as _);
    SetBkMode(dc, TRANSPARENT as i32);
    // com o fundo baixo, um contorno escuro de 1 px mantém o texto legível sobre o jogo
    let escrever = |dc: HDC, txt: &[u16], rc: &RECT, fl: u32, cor_t: u32| {
        if contorno {
            SetTextColor(dc, 0x0002_0202);
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (1, 1)] {
                let mut r2 = RECT { left: rc.left + dx, top: rc.top + dy, right: rc.right + dx, bottom: rc.bottom + dy };
                DrawTextW(dc, txt.as_ptr(), -1, &mut r2, fl);
            }
        }
        SetTextColor(dc, cor_t);
        let mut r2 = *rc;
        DrawTextW(dc, txt.as_ptr(), -1, &mut r2, fl);
    };

    let f1 = fonte(s(38), 800, "Segoe UI Symbol");
    let old = SelectObject(dc, f1 as _);
    let rs = RECT { left: s(6), top: 0, right: s(50), bottom: r.bottom };
    let sim = w(&c.simbolo);
    escrever(dc, &sim, &rs, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX, cor(&c.cor));

    let f2 = fonte(s(15), 600, "Segoe UI");
    SelectObject(dc, f2 as _);
    let rt = RECT { left: s(56), top: s(8), right: r.right - s(8), bottom: s(28) };
    let t = w(&c.titulo);
    escrever(dc, &t, &rt, DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, 0x007A_C7E6);

    let f3 = fonte(s(13), 400, "Segoe UI");
    SelectObject(dc, f3 as _);
    for (i, l) in c.linhas.iter().enumerate() {
        let cor_l = if l.starts_with('+') { 0x004F_D18F } else if l.starts_with('−') || l.starts_with('-') { 0x0070_80F0 } else if ["Falta", "Não", "Needs", "Not "].iter().any(|p| l.starts_with(p)) { 0x0030_A0F0 } else { 0x00B8_CFD8 };
        let top = s(30 + 18 * i as i32);
        let rl = RECT { left: s(56), top, right: r.right - s(8), bottom: top + s(18) };
        let lw16 = w(l);
        escrever(dc, &lw16, &rl, DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX, cor_l);
    }
    SelectObject(dc, old);
    DeleteObject(f1 as _);
    DeleteObject(f2 as _);
    DeleteObject(f3 as _);
    GdiFlush();
    alfa_pixels(std::slice::from_raw_parts_mut(bits as *mut u8, (lw * lh * 4) as usize), fundo_pct, texto_pct);
    let pos = POINT { x, y };
    let tam = SIZE { cx: lw, cy: lh };
    let origem = POINT { x: 0, y: 0 };
    let bf = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
    UpdateLayeredWindow(h, tela, &pos, &tam, dc, &origem, 0, &bf, ULW_ALPHA);
    SelectObject(dc, bmp_ant);
    DeleteObject(bmp as _);
    DeleteDC(dc);
    ReleaseDC(std::ptr::null_mut(), tela);
}

/// Redesenha no lugar e tamanho atuais (troca de aparência com a seta à vista).
unsafe fn redesenhar(h: HWND) {
    if IsWindowVisible(h) == 0 {
        return;
    }
    let mut r: RECT = std::mem::zeroed();
    GetWindowRect(h, &mut r);
    desenhar(h, r.left, r.top, r.right - r.left, r.bottom - r.top);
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
            desenhar(h, x, y, lw, lh);
            SetWindowPos(h, HWND_TOPMOST, x, y, lw, lh, SWP_NOACTIVATE | SWP_SHOWWINDOW);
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
        WM_REDESENHAR => {
            redesenhar(h);
            0
        }
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
