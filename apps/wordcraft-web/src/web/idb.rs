//! IndexedDB store for the browser autosave draft.

use wasm_bindgen::JsCast as _;
use wasm_bindgen_futures::JsFuture;
use web_sys::{IdbDatabase, IdbRequest, IdbTransactionMode};

const DB: &str = "eestiword";
const STORE: &str = "autosave";
const KEY: &str = "current";

/// One autosaved document.
#[derive(Clone)]
pub struct Draft {
    pub name: String,
    pub path: String,
    pub bytes: Vec<u8>,
}

fn request(req: IdbRequest) -> js_sys::Promise {
    js_sys::Promise::new(&mut |resolve, reject| {
        let ok = resolve.clone();
        let err = reject.clone();
        let on_ok = wasm_bindgen::closure::Closure::once(move |e: web_sys::Event| {
            if let Some(target) = e.target()
                && let Ok(req) = target.dyn_into::<IdbRequest>()
            {
                let _ = ok.call1(&wasm_bindgen::JsValue::NULL, &req.result().unwrap_or(wasm_bindgen::JsValue::NULL));
            }
        });
        let on_err = wasm_bindgen::closure::Closure::once(move |_e: web_sys::Event| {
            let _ = err.call1(&wasm_bindgen::JsValue::NULL, &wasm_bindgen::JsValue::from_str("IndexedDB request failed"));
        });
        req.set_onsuccess(Some(on_ok.as_ref().unchecked_ref()));
        req.set_onerror(Some(on_err.as_ref().unchecked_ref()));
        on_ok.forget();
        on_err.forget();
    })
}

async fn open() -> Result<IdbDatabase, String> {
    let window = web_sys::window().ok_or("no window")?;
    let factory = window.indexed_db().map_err(|e| format!("{e:?}"))?.ok_or("IndexedDB is unavailable")?;
    let open = factory.open_with_u32(DB, 1).map_err(|e| format!("{e:?}"))?;
    let on_upgrade = wasm_bindgen::closure::Closure::once(move |e: web_sys::Event| {
        let Some(target) = e.target() else { return };
        let Ok(req) = target.dyn_into::<web_sys::IdbOpenDbRequest>() else { return };
        if let Ok(db) = req.result().and_then(|v| v.dyn_into::<IdbDatabase>())
            && !db.object_store_names().contains(STORE)
        {
            let _ = db.create_object_store(STORE);
        }
    });
    open.set_onupgradeneeded(Some(on_upgrade.as_ref().unchecked_ref()));
    on_upgrade.forget();
    let db = JsFuture::from(request(open.unchecked_into())).await.map_err(|e| format!("{e:?}"))?;
    db.dyn_into::<IdbDatabase>().map_err(|_| "IndexedDB open did not return a database".into())
}

fn object(draft: &Draft) -> Result<js_sys::Object, String> {
    let obj = js_sys::Object::new();
    js_sys::Reflect::set(&obj, &"name".into(), &draft.name.clone().into()).map_err(|e| format!("{e:?}"))?;
    js_sys::Reflect::set(&obj, &"path".into(), &draft.path.clone().into()).map_err(|e| format!("{e:?}"))?;
    let array = js_sys::Uint8Array::from(draft.bytes.as_slice());
    js_sys::Reflect::set(&obj, &"bytes".into(), &array).map_err(|e| format!("{e:?}"))?;
    Ok(obj)
}

fn from_value(value: wasm_bindgen::JsValue) -> Option<Draft> {
    if value.is_null() || value.is_undefined() {
        return None;
    }
    let name = js_sys::Reflect::get(&value, &"name".into()).ok()?.as_string().unwrap_or_default();
    let path = js_sys::Reflect::get(&value, &"path".into()).ok()?.as_string().unwrap_or_default();
    let bytes_val = js_sys::Reflect::get(&value, &"bytes".into()).ok()?;
    let bytes = if let Ok(array) = bytes_val.clone().dyn_into::<js_sys::Uint8Array>() {
        array.to_vec()
    } else {
        return None;
    };
    Some(Draft { name, path, bytes })
}

/// Writes the current draft.
pub async fn put(draft: &Draft) -> Result<(), String> {
    let db = open().await?;
    let tx = db.transaction_with_str_and_mode(STORE, IdbTransactionMode::Readwrite).map_err(|e| format!("{e:?}"))?;
    let store = tx.object_store(STORE).map_err(|e| format!("{e:?}"))?;
    let req = store.put_with_key(&object(draft)?.into(), &KEY.into()).map_err(|e| format!("{e:?}"))?;
    JsFuture::from(request(req)).await.map_err(|e| format!("{e:?}"))?;
    Ok(())
}

/// Reads the current draft, if any.
pub async fn get() -> Result<Option<Draft>, String> {
    let db = open().await?;
    let tx = db.transaction_with_str(STORE).map_err(|e| format!("{e:?}"))?;
    let store = tx.object_store(STORE).map_err(|e| format!("{e:?}"))?;
    let req = store.get(&KEY.into()).map_err(|e| format!("{e:?}"))?;
    let value = JsFuture::from(request(req)).await.map_err(|e| format!("{e:?}"))?;
    Ok(from_value(value))
}

/// Removes the current draft.
pub async fn clear() -> Result<(), String> {
    let db = open().await?;
    let tx = db.transaction_with_str_and_mode(STORE, IdbTransactionMode::Readwrite).map_err(|e| format!("{e:?}"))?;
    let store = tx.object_store(STORE).map_err(|e| format!("{e:?}"))?;
    let req = store.delete(&KEY.into()).map_err(|e| format!("{e:?}"))?;
    JsFuture::from(request(req)).await.map_err(|e| format!("{e:?}"))?;
    Ok(())
}
