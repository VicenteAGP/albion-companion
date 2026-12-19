//! Tarea en segundo plano: un hilo que deja su resultado en un `Arc<Mutex>` y despierta la UI.

use eframe::egui;
use std::sync::{Arc, Mutex};

enum State<T> {
    Idle,
    Running,
    Ready(Result<T, String>),
}

pub struct Job<T> {
    state: Arc<Mutex<State<T>>>,
}

impl<T: Send + 'static> Job<T> {
    pub fn new() -> Self {
        Job { state: Arc::new(Mutex::new(State::Idle)) }
    }

    pub fn busy(&self) -> bool {
        matches!(*self.state.lock().unwrap(), State::Running)
    }

    /// Lanza `f` en un hilo; ignora la llamada si ya hay una tarea en curso.
    pub fn start(&self, ctx: &egui::Context, f: impl FnOnce() -> Result<T, String> + Send + 'static) {
        {
            let mut s = self.state.lock().unwrap();
            if matches!(*s, State::Running) {
                return;
            }
            *s = State::Running;
        }
        let state = Arc::clone(&self.state);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let res = f();
            *state.lock().unwrap() = State::Ready(res);
            ctx.request_repaint();
        });
    }

    /// Devuelve el resultado una sola vez, cuando la tarea terminó.
    pub fn take(&self) -> Option<Result<T, String>> {
        let mut s = self.state.lock().unwrap();
        if matches!(*s, State::Ready(_)) {
            if let State::Ready(r) = std::mem::replace(&mut *s, State::Idle) {
                return Some(r);
            }
        }
        None
    }
}
