//! El botón lateral del ratón que aparta el notch.
//!
//! El navegador va atrás o adelante al soltar ese botón, así que al notch no le basta con
//! enterarse: se lo tiene que quedar, y eso solo lo puede un gancho de ratón.
//! Está puesto solo mientras el puntero está sobre el notch o el botón sigue
//! pulsado, en su propio hilo (`notchi-mouse`), que el resto del tiempo duerme.
//! Todo lo que no sea ese botón pasa sin mirarlo.

use crate::events::{AppEvent, EventSink};
use notchi_core::step_aside::{press, Press};
use std::cell::RefCell;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;
use windows::core::Error;
use windows::Win32::Foundation::{E_FAIL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, PeekMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, HC_ACTION, HHOOK, MSG,
    MSLLHOOKSTRUCT, PM_NOREMOVE, WH_MOUSE_LL, WM_APP, WM_QUIT, WM_XBUTTONDOWN, WM_XBUTTONUP,
};

/// Al hilo: mirar si el gancho tiene que estar puesto.
const WM_SYNC: u32 = WM_APP + 30;

/// Los botones elegidos, solo con el puntero sobre el notch.
static WANTED: AtomicU8 = AtomicU8::new(0);
/// El que se quedó el notch.
static HELD: AtomicU8 = AtomicU8::new(0);

thread_local! {
    static SINK: RefCell<Option<EventSink>> = const { RefCell::new(None) };
}

pub struct SideButton {
    tid: u32,
    thread: Option<JoinHandle<()>>,
}

impl SideButton {
    pub fn start(sink: EventSink) -> windows::core::Result<Self> {
        let (ready_tx, ready_rx) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("notchi-mouse".into())
            .spawn(move || run(sink, ready_tx))
            .map_err(|e| Error::new(E_FAIL, format!("mouse thread: {e}")))?;
        let tid = ready_rx.recv().map_err(|_| Error::new(E_FAIL, "mouse thread died"))?;
        Ok(Self { tid, thread: Some(thread) })
    }

    /// Los botones que quiere ahora el notch; 0, ninguno: el puntero no está
    /// encima.
    pub fn want(&self, buttons: u8) {
        if WANTED.swap(buttons, Ordering::Relaxed) != buttons {
            sync(self.tid);
        }
    }
}

impl Drop for SideButton {
    fn drop(&mut self) {
        WANTED.store(0, Ordering::Relaxed);
        unsafe {
            let _ = PostThreadMessageW(self.tid, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn sync(tid: u32) {
    unsafe {
        let _ = PostThreadMessageW(tid, WM_SYNC, WPARAM(0), LPARAM(0));
    }
}

fn run(sink: EventSink, ready: mpsc::Sender<u32>) {
    SINK.set(Some(sink));
    let mut msg = MSG::default();
    // Crea la cola antes de decir que está listo: sin ella, los mensajes se pierden.
    unsafe {
        let _ = PeekMessageW(&mut msg, HWND::default(), 0, 0, PM_NOREMOVE);
    }
    let _ = ready.send(unsafe { GetCurrentThreadId() });
    let mut hook: Option<HHOOK> = None;
    while unsafe { GetMessageW(&mut msg, HWND::default(), 0, 0) }.as_bool() {
        if msg.message != WM_SYNC {
            continue;
        }
        let want = WANTED.load(Ordering::Relaxed) != 0 || HELD.load(Ordering::Relaxed) != 0;
        match (want, hook) {
            (true, None) => {
                let set = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), GetModuleHandleW(None).unwrap_or_default(), 0) };
                match set {
                    Ok(h) => hook = Some(h),
                    Err(e) => crate::pwarn!("side button: no mouse hook ({e})"),
                }
            }
            (false, Some(h)) => {
                unhook(h);
                hook = None;
            }
            _ => {}
        }
    }
    if let Some(h) = hook {
        unhook(h);
    }
    HELD.store(0, Ordering::Relaxed);
}

fn unhook(h: HHOOK) {
    unsafe {
        let _ = UnhookWindowsHookEx(h);
    }
}

unsafe extern "system" fn on_mouse(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let msg = wp.0 as u32;
    if code == HC_ACTION as i32 && matches!(msg, WM_XBUTTONDOWN | WM_XBUTTONUP) {
        // SAFETY: con HC_ACTION, lParam apunta a un MSLLHOOKSTRUCT válido
        // mientras dura la llamada.
        let button = unsafe { (*(lp.0 as *const MSLLHOOKSTRUCT)).mouseData >> 16 } as u8;
        let wanted = WANTED.load(Ordering::Relaxed);
        let what = press(button, msg == WM_XBUTTONDOWN, wanted, wanted != 0, HELD.load(Ordering::Relaxed));
        if what != Press::Pass {
            let down = what == Press::Down;
            HELD.store(if down { button } else { 0 }, Ordering::Relaxed);
            SINK.with_borrow(|s| {
                if let Some(s) = s {
                    s.send(AppEvent::AsideButton(down));
                }
            });
            if !down {
                sync(unsafe { GetCurrentThreadId() });
            }
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}
