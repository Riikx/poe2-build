//! Leitura de tela SOB COMANDO (Ctrl+Shift+S): print só da área da janela do jogo
//! onde fica o rastreador de missões (lado direito) + OCR local do Windows.
//! Nunca roda em loop; nada sai do computador.

use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Security::Cryptography::CryptographicBuffer;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Janela do jogo (para testes: POE2BUILD_OCR_JANELA=<título exato>).
pub fn janela_jogo() -> Option<isize> {
    unsafe {
        if let Ok(t) = std::env::var("POE2BUILD_OCR_JANELA") {
            let h = FindWindowW(std::ptr::null(), w(&t).as_ptr());
            return (!h.is_null()).then_some(h as isize);
        }
        let mut h = FindWindowW(w("POEWindowClass").as_ptr(), std::ptr::null());
        if h.is_null() {
            h = FindWindowW(std::ptr::null(), w("Path of Exile 2").as_ptr());
        }
        (!h.is_null()).then_some(h as isize)
    }
}

/// Captura a faixa direita da área cliente do jogo (BGRA, de cima para baixo).
pub fn capturar(hwnd: isize) -> Result<(Vec<u8>, i32, i32), String> {
    unsafe {
        let h = hwnd as HWND;
        if IsIconic(h) != 0 {
            return Err("O jogo está minimizado.".into());
        }
        let mut rc: RECT = std::mem::zeroed();
        GetClientRect(h, &mut rc);
        let mut pt = POINT { x: 0, y: 0 };
        ClientToScreen(h, &mut pt);
        let (cw, ch) = (rc.right - rc.left, rc.bottom - rc.top);
        if cw < 200 || ch < 200 {
            return Err("Janela do jogo pequena demais.".into());
        }
        // rastreador de missões: lado direito, abaixo do minimapa
        let (x0, y0, lw, lh) = (pt.x + cw * 64 / 100, pt.y + ch * 12 / 100, cw * 36 / 100, ch * 58 / 100);
        Ok((capturar_tela(x0, y0, lw, lh)?, lw, lh))
    }
}

/// Copia um retângulo da tela (coordenadas de tela) em BGRA, de cima para baixo.
pub fn capturar_tela(x0: i32, y0: i32, lw: i32, lh: i32) -> Result<Vec<u8>, String> {
    unsafe {
        let tela = GetDC(std::ptr::null_mut());
        let mem = CreateCompatibleDC(tela);
        let bmp = CreateCompatibleBitmap(tela, lw, lh);
        let antigo = SelectObject(mem, bmp as _);
        BitBlt(mem, 0, 0, lw, lh, tela, x0, y0, SRCCOPY | CAPTUREBLT);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = lw;
        bi.bmiHeader.biHeight = -lh;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB;
        let mut buf = vec![0u8; (lw * lh * 4) as usize];
        let ok = GetDIBits(mem, bmp, 0, lh as u32, buf.as_mut_ptr() as _, &mut bi, DIB_RGB_COLORS);
        SelectObject(mem, antigo);
        DeleteObject(bmp as _);
        DeleteDC(mem);
        ReleaseDC(std::ptr::null_mut(), tela);
        if ok == 0 {
            return Err("Não consegui capturar a tela.".into());
        }
        for px in buf.chunks_exact_mut(4) {
            px[3] = 255;
        }
        Ok(buf)
    }
}

/// Amplia 2× (texto pequeno do jogo fica mais legível para o OCR).
fn ampliar(buf: &[u8], lw: i32, lh: i32) -> Vec<u8> {
    let (lw, lh) = (lw as usize, lh as usize);
    let mut out = vec![0u8; lw * lh * 16];
    for y in 0..lh * 2 {
        for x in 0..lw * 2 {
            let o = (y * lw * 2 + x) * 4;
            let i = ((y / 2) * lw + x / 2) * 4;
            out[o..o + 4].copy_from_slice(&buf[i..i + 4]);
        }
    }
    out
}

pub fn ocr(buf: Vec<u8>, lw: i32, lh: i32) -> Result<Vec<String>, String> {
    let e = |e: windows::core::Error| format!("OCR do Windows: {}", e.message());
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let max = OcrEngine::MaxImageDimension().map_err(e)? as i32;
    let (dados, lw, lh) = if lw * 2 <= max && lh * 2 <= max { (ampliar(&buf, lw, lh), lw * 2, lh * 2) } else { (buf, lw, lh) };
    let ib = CryptographicBuffer::CreateFromByteArray(&dados).map_err(e)?;
    let bmp = SoftwareBitmap::CreateCopyFromBuffer(&ib, BitmapPixelFormat::Bgra8, lw, lh).map_err(e)?;
    let motor = OcrEngine::TryCreateFromUserProfileLanguages()
        .map_err(|_| "Nenhum idioma de OCR instalado no Windows (Configurações → Idioma → recursos opcionais).".to_string())?;
    let res = motor.RecognizeAsync(&bmp).map_err(e)?.join().map_err(e)?;
    let mut linhas = Vec::new();
    for l in res.Lines().map_err(e)? {
        let t = l.Text().map_err(e)?.to_string();
        if t.trim().chars().count() > 2 {
            linhas.push(t.trim().to_string());
        }
    }
    Ok(linhas)
}
