//! Optional Vabamorf spelling from the published WASM module. Hyphenation stays on the built-in lists.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

/// ABI version this host speaks.
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
pub const ABI_VERSION: i32 = 2;
/// Published module.
pub const WASM_URL: &str = "https://app.eestiword.ee/vabamorf/vabamorf-2.wasm";
/// Same-origin fallback when the app is served from app.eestiword.ee.
pub const WASM_PATH: &str = "/vabamorf/vabamorf-2.wasm";

static WANTED: OnceLock<Mutex<bool>> = OnceLock::new();
static STATUS: OnceLock<Mutex<LoadStatus>> = OnceLock::new();
static GENERATION: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum LoadStatus {
    #[default]
    Idle,
    Loading,
    Ready,
    Failed(String),
}

fn wanted_flag() -> &'static Mutex<bool> {
    WANTED.get_or_init(|| Mutex::new(false))
}

fn status_slot() -> &'static Mutex<LoadStatus> {
    STATUS.get_or_init(|| Mutex::new(LoadStatus::Idle))
}

fn bump() {
    GENERATION.fetch_add(1, Ordering::Relaxed);
}

pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

pub fn set_wanted(on: bool) {
    if let Ok(mut w) = wanted_flag().lock()
        && *w != on
    {
        *w = on;
        if on && matches!(status(), LoadStatus::Failed(_)) {
            set_status(LoadStatus::Idle);
        }
        bump();
    }
}

pub fn wanted() -> bool {
    wanted_flag().lock().map(|w| *w).unwrap_or(false)
}

pub fn status() -> LoadStatus {
    status_slot().lock().map(|s| s.clone()).unwrap_or_default()
}

pub fn set_status(status: LoadStatus) {
    if let Ok(mut s) = status_slot().lock()
        && *s != status
    {
        *s = status;
        bump();
    }
}

pub fn ready() -> bool {
    matches!(status(), LoadStatus::Ready)
}

/// Whether a load should start.
pub fn needs_load() -> bool {
    wanted() && matches!(status(), LoadStatus::Idle)
}

/// Records that the published module cannot run here.
pub fn mark_unavailable(reason: &str) {
    set_status(LoadStatus::Failed(reason.to_string()));
}

/// Checks one word. `None` means Vabamorf is not ready, so the caller should use the built-in lists.
pub fn check_word(word: &str) -> Option<bool> {
    if !ready() {
        return None;
    }
    check_word_ready(word)
}

/// Suggestions for one word, or `None` when Vabamorf is not ready.
pub fn suggest_word(word: &str) -> Option<Vec<String>> {
    if !ready() {
        return None;
    }
    suggest_word_ready(word)
}

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
fn check_word_ready(_word: &str) -> Option<bool> {
    None
}

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
fn suggest_word_ready(_word: &str) -> Option<Vec<String>> {
    None
}

/// Native builds cannot run the browser WASM module.
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
pub async fn load_async() -> Result<(), String> {
    let err = "Vabamorf spelling runs in the web app".to_string();
    set_status(LoadStatus::Failed(err.clone()));
    Err(err)
}

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod web {
    use std::cell::RefCell;

    use js_sys::{Function, Object, Reflect, Uint8Array, WebAssembly};
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    use super::{ABI_VERSION, WASM_PATH, WASM_URL};

    thread_local! {
        static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
    }

    struct Host {
        memory: WebAssembly::Memory,
        spell_alloc: Function,
        spell_free: Function,
        spell_check: Function,
        spell_suggest: Function,
        spell_suggestion_ptr: Function,
        spell_suggestion_len: Function,
        _keep4: Vec<Closure<dyn FnMut(JsValue, JsValue, JsValue, JsValue) -> JsValue>>,
        _keep3: Vec<Closure<dyn FnMut(JsValue, JsValue, JsValue) -> JsValue>>,
        _keep_notify: Vec<Closure<dyn FnMut(JsValue)>>,
        _keep1r: Vec<Closure<dyn FnMut(JsValue) -> JsValue>>,
    }

    pub async fn load_async() -> Result<(), String> {
        let bytes = fetch_wasm().await?;
        instantiate_async(&bytes).await
    }

    async fn fetch_wasm() -> Result<Vec<u8>, String> {
        match fetch_bytes(WASM_URL).await {
            Ok(b) => Ok(b),
            Err(first) => fetch_bytes(WASM_PATH).await.map_err(|second| format!("{first}; {second}")),
        }
    }

    async fn fetch_bytes(url: &str) -> Result<Vec<u8>, String> {
        let opts = RequestInit::new();
        opts.set_method("GET");
        opts.set_mode(RequestMode::Cors);
        let request = Request::new_with_str_and_init(url, &opts).map_err(|e| format!("{e:?}"))?;
        let window = web_sys::window().ok_or_else(|| "no window".to_string())?;
        let resp = JsFuture::from(window.fetch_with_request(&request)).await.map_err(|e| format!("{e:?}"))?;
        let resp: Response = resp.dyn_into().map_err(|e| format!("{e:?}"))?;
        if !resp.ok() {
            return Err(format!("Vabamorf download {}", resp.status()));
        }
        let buf = JsFuture::from(resp.array_buffer().map_err(|e| format!("{e:?}"))?).await.map_err(|e| format!("{e:?}"))?;
        Ok(Uint8Array::new(&buf).to_vec())
    }

    async fn instantiate_async(bytes: &[u8]) -> Result<(), String> {
        let memory_slot: std::rc::Rc<RefCell<Option<WebAssembly::Memory>>> = std::rc::Rc::new(RefCell::new(None));
        let mut keep4 = Vec::new();
        let mut keep3 = Vec::new();
        let mut keep_notify = Vec::new();
        let mut keep1r = Vec::new();

        let notify = Closure::wrap(Box::new(|_pages: JsValue| {}) as Box<dyn FnMut(JsValue)>);
        let env = Object::new();
        Reflect::set(&env, &"emscripten_notify_memory_growth".into(), notify.as_ref()).map_err(|e| format!("{e:?}"))?;
        keep_notify.push(notify);

        let wasi = Object::new();
        let mem_write = memory_slot.clone();
        let fd_write = Closure::wrap(Box::new(move |_fd: JsValue, _iovs: JsValue, _len: JsValue, nwritten: JsValue| -> JsValue {
            if let Some(memory) = mem_write.borrow().as_ref()
                && let Some(ptr) = nwritten.as_f64()
            {
                write_u32(memory, ptr as u32, 0);
            }
            JsValue::from(0)
        }) as Box<dyn FnMut(JsValue, JsValue, JsValue, JsValue) -> JsValue>);
        Reflect::set(&wasi, &"fd_write".into(), fd_write.as_ref()).map_err(|e| format!("{e:?}"))?;
        keep4.push(fd_write);

        let mem_read = memory_slot.clone();
        let fd_read = Closure::wrap(Box::new(move |_fd: JsValue, _iovs: JsValue, _len: JsValue, nread: JsValue| -> JsValue {
            if let Some(memory) = mem_read.borrow().as_ref()
                && let Some(ptr) = nread.as_f64()
            {
                write_u32(memory, ptr as u32, 0);
            }
            JsValue::from(0)
        }) as Box<dyn FnMut(JsValue, JsValue, JsValue, JsValue) -> JsValue>);
        Reflect::set(&wasi, &"fd_read".into(), fd_read.as_ref()).map_err(|e| format!("{e:?}"))?;
        keep4.push(fd_read);

        let fd_close = Closure::wrap(Box::new(|_fd: JsValue| JsValue::from(0)) as Box<dyn FnMut(JsValue) -> JsValue>);
        Reflect::set(&wasi, &"fd_close".into(), fd_close.as_ref()).map_err(|e| format!("{e:?}"))?;
        keep1r.push(fd_close);

        let mem_seek = memory_slot.clone();
        let fd_seek = Closure::wrap(Box::new(move |_fd: JsValue, _off: JsValue, _whence: JsValue, new_off: JsValue| -> JsValue {
            if let Some(memory) = mem_seek.borrow().as_ref()
                && let Some(ptr) = new_off.as_f64()
            {
                write_u64(memory, ptr as u32, 0);
            }
            JsValue::from(0)
        }) as Box<dyn FnMut(JsValue, JsValue, JsValue, JsValue) -> JsValue>);
        Reflect::set(&wasi, &"fd_seek".into(), fd_seek.as_ref()).map_err(|e| format!("{e:?}"))?;
        keep4.push(fd_seek);

        let mem_clock = memory_slot.clone();
        let clock = Closure::wrap(Box::new(move |_id: JsValue, _prec: JsValue, out_ptr: JsValue| -> JsValue {
            if let Some(memory) = mem_clock.borrow().as_ref()
                && let Some(ptr) = out_ptr.as_f64()
            {
                let nanos = (js_sys::Date::now() as u64).saturating_mul(1_000_000);
                write_u64(memory, ptr as u32, nanos);
            }
            JsValue::from(0)
        }) as Box<dyn FnMut(JsValue, JsValue, JsValue) -> JsValue>);
        Reflect::set(&wasi, &"clock_time_get".into(), clock.as_ref()).map_err(|e| format!("{e:?}"))?;
        keep3.push(clock);

        let imports = Object::new();
        Reflect::set(&imports, &"env".into(), &env).map_err(|e| format!("{e:?}"))?;
        Reflect::set(&imports, &"wasi_snapshot_preview1".into(), &wasi).map_err(|e| format!("{e:?}"))?;

        let result = JsFuture::from(WebAssembly::instantiate_buffer(bytes, &imports)).await.map_err(|e| format!("{e:?}"))?;
        let instance = Reflect::get(&result, &"instance".into()).map_err(|e| format!("{e:?}"))?;
        let exports = Reflect::get(&instance, &"exports".into()).map_err(|e| format!("{e:?}"))?;
        let memory: WebAssembly::Memory =
            Reflect::get(&exports, &"memory".into()).map_err(|e| format!("{e:?}"))?.dyn_into().map_err(|e| format!("{e:?}"))?;
        *memory_slot.borrow_mut() = Some(memory.clone());

        call0(&exports, "_initialize")?;
        let version = call0(&exports, "spell_version")?.as_f64().unwrap_or(0.0) as i32;
        if version != ABI_VERSION {
            return Err(format!("Vabamorf ABI {version}, expected {ABI_VERSION}"));
        }
        let init = call0(&exports, "spell_init")?.as_f64().unwrap_or(-4.0) as i32;
        if init != 0 {
            return Err(format!("Vabamorf dictionary init failed ({init})"));
        }

        HOST.with(|h| {
            *h.borrow_mut() = Some(Host {
                memory,
                spell_alloc: func(&exports, "spell_alloc")?,
                spell_free: func(&exports, "spell_free")?,
                spell_check: func(&exports, "spell_check")?,
                spell_suggest: func(&exports, "spell_suggest")?,
                spell_suggestion_ptr: func(&exports, "spell_suggestion_ptr")?,
                spell_suggestion_len: func(&exports, "spell_suggestion_len")?,
                _keep4: keep4,
                _keep3: keep3,
                _keep_notify: keep_notify,
                _keep1r: keep1r,
            });
            Ok(())
        })
    }

    fn func(exports: &JsValue, name: &str) -> Result<Function, String> {
        Reflect::get(exports, &name.into()).map_err(|e| format!("{e:?}"))?.dyn_into().map_err(|_| format!("missing export {name}"))
    }

    fn call0(exports: &JsValue, name: &str) -> Result<JsValue, String> {
        func(exports, name)?.call0(&JsValue::NULL).map_err(|e| format!("{e:?}"))
    }

    fn write_u32(memory: &WebAssembly::Memory, ptr: u32, value: u32) {
        let view = Uint8Array::new_with_byte_offset_and_length(&memory.buffer(), ptr, 4);
        view.copy_from(&value.to_le_bytes());
    }

    fn write_u64(memory: &WebAssembly::Memory, ptr: u32, value: u64) {
        let view = Uint8Array::new_with_byte_offset_and_length(&memory.buffer(), ptr, 8);
        view.copy_from(&value.to_le_bytes());
    }

    pub fn check_word_ready(word: &str) -> Option<bool> {
        HOST.with(|h| {
            let host = h.borrow();
            let host = host.as_ref()?;
            with_word(host, word, |ptr, len| {
                let code = host.spell_check.call2(&JsValue::NULL, &JsValue::from(ptr), &JsValue::from(len)).ok()?.as_f64()? as i32;
                match code {
                    1 => Some(true),
                    0 => Some(false),
                    _ => None,
                }
            })
        })
    }

    pub fn suggest_word_ready(word: &str) -> Option<Vec<String>> {
        HOST.with(|h| {
            let host = h.borrow();
            let host = host.as_ref()?;
            with_word(host, word, |ptr, len| {
                let count = host.spell_suggest.call2(&JsValue::NULL, &JsValue::from(ptr), &JsValue::from(len)).ok()?.as_f64()? as i32;
                if count < 0 {
                    return None;
                }
                let mut out = Vec::new();
                for i in 0..count {
                    let ptr = host.spell_suggestion_ptr.call1(&JsValue::NULL, &JsValue::from(i)).ok()?.as_f64()? as u32;
                    let len = host.spell_suggestion_len.call1(&JsValue::NULL, &JsValue::from(i)).ok()?.as_f64()? as u32;
                    if ptr == 0 || len == 0 {
                        continue;
                    }
                    let view = Uint8Array::new_with_byte_offset_and_length(&host.memory.buffer(), ptr, len);
                    if let Ok(s) = String::from_utf8(view.to_vec()) {
                        out.push(s);
                    }
                }
                Some(out)
            })
        })
    }

    fn with_word<T>(host: &Host, word: &str, f: impl FnOnce(i32, i32) -> Option<T>) -> Option<T> {
        let bytes = word.as_bytes();
        if bytes.len() > 4096 {
            return None;
        }
        let len = bytes.len() as i32;
        let ptr = host.spell_alloc.call1(&JsValue::NULL, &JsValue::from(len)).ok()?.as_f64()? as i32;
        if ptr == 0 && len != 0 {
            return None;
        }
        if len > 0 {
            let view = Uint8Array::new_with_byte_offset_and_length(&host.memory.buffer(), ptr as u32, len as u32);
            view.copy_from(bytes);
        }
        let out = f(ptr, len);
        let _ = host.spell_free.call2(&JsValue::NULL, &JsValue::from(ptr), &JsValue::from(len));
        out
    }
}

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
fn check_word_ready(word: &str) -> Option<bool> {
    web::check_word_ready(word)
}

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
fn suggest_word_ready(word: &str) -> Option<Vec<String>> {
    web::suggest_word_ready(word)
}

/// Downloads and starts the published Vabamorf module.
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
pub async fn load_async() -> Result<(), String> {
    set_status(LoadStatus::Loading);
    match web::load_async().await {
        Ok(()) => {
            set_status(LoadStatus::Ready);
            Ok(())
        }
        Err(e) => {
            set_status(LoadStatus::Failed(e.clone()));
            Err(e)
        }
    }
}
