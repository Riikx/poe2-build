//! Pequenas chamadas Win32 que o Tauri não expõe.

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    /// Opacidade da janela inteira (0.2–1.0) via janela "layered".
    pub fn opacidade(hwnd: isize, a: f64) {
        unsafe {
            let h = hwnd as HWND;
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
            if a >= 0.995 {
                SetWindowLongPtrW(h, GWL_EXSTYLE, ex & !(WS_EX_LAYERED as isize));
            } else {
                SetWindowLongPtrW(h, GWL_EXSTYLE, ex | WS_EX_LAYERED as isize);
                let v = (a.clamp(0.2, 1.0) * 255.0).round() as u8;
                SetLayeredWindowAttributes(h, 0, v, LWA_ALPHA);
            }
        }
    }

    /// Mostra a janela; sem `ativar`, não tira o foco do jogo.
    /// (Mostrar/esconder sempre por aqui: o hide() do Tauri regrava os estilos
    /// da janela e apagaria a opacidade.)
    pub fn mostrar(hwnd: isize, ativar: bool) {
        unsafe {
            ShowWindow(hwnd as HWND, if ativar { SW_SHOW } else { SW_SHOWNOACTIVATE });
        }
    }

    /// No overlay: clicar na janela não ativa (o jogo continua com o foco).
    pub fn sem_ativacao(hwnd: isize, sim: bool) {
        unsafe {
            let h = hwnd as HWND;
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
            let novo = if sim { ex | WS_EX_NOACTIVATE as isize } else { ex & !(WS_EX_NOACTIVATE as isize) };
            if novo != ex {
                SetWindowLongPtrW(h, GWL_EXSTYLE, novo);
            }
        }
    }

    pub fn esconder(hwnd: isize) {
        unsafe {
            ShowWindow(hwnd as HWND, SW_HIDE);
        }
    }

    pub fn visivel(hwnd: isize) -> bool {
        unsafe { IsWindowVisible(hwnd as HWND) != 0 && IsIconic(hwnd as HWND) == 0 }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn opacidade(_: isize, _: f64) {}
    pub fn mostrar(_: isize, _: bool) {}
    pub fn esconder(_: isize) {}
    pub fn sem_ativacao(_: isize, _: bool) {}
    pub fn visivel(_: isize) -> bool {
        true
    }
}

pub use imp::*;
