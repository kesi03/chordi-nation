//! Web MIDI input via `navigator.requestMIDIAccess()`.
//! Raw JS interop is used because web-sys does not expose the MIDI types.
//! Note: browsers require a secure context (https or localhost) for Web MIDI.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

/// Request MIDI access and call `on_note(status, data1, data2)` for every
/// incoming MIDI message, and `on_status(message)` for progress reporting.
pub fn enable_midi<F, G>(on_note: F, on_status: G)
where
    F: FnMut(u8, u8, u8) + 'static,
    G: FnMut(String) + 'static,
{
    let note_handler = Rc::new(RefCell::new(on_note));
    let status_handler = Rc::new(RefCell::new(on_status));

    wasm_bindgen_futures::spawn_local(async move {
        let Some(window) = web_sys::window() else {
            status_handler.borrow_mut()("No window available".to_string());
            return;
        };
        let navigator: JsValue = window.navigator().into();
        let request = match js_sys::Reflect::get(&navigator, &JsValue::from_str("requestMIDIAccess")) {
            Ok(v) => v,
            Err(_) => {
                status_handler.borrow_mut()(
                    "Web MIDI is not available in this browser. Try Chrome/Edge over HTTPS or localhost."
                        .to_string(),
                );
                return;
            }
        };
        let Some(func) = request.dyn_ref::<js_sys::Function>() else {
            status_handler.borrow_mut()("requestMIDIAccess is not callable".to_string());
            return;
        };
        let promise = match func.call1(&JsValue::UNDEFINED, &JsValue::from_bool(true)) {
            Ok(p) => p,
            Err(_) => {
                status_handler.borrow_mut()("MIDI access was denied".to_string());
                return;
            }
        };
        let promise_typed: js_sys::Promise<JsValue> = promise.unchecked_into();
        let access = match JsFuture::from(promise_typed).await {
            Ok(a) => a,
            Err(_) => {
                status_handler.borrow_mut()("MIDI access request failed".to_string());
                return;
            }
        };

        let inputs = match js_sys::Reflect::get(&access, &JsValue::from_str("inputs")) {
            Ok(i) => i,
            Err(_) => {
                status_handler.borrow_mut()("Could not read MIDI inputs".to_string());
                return;
            }
        };
        let for_each = match js_sys::Reflect::get(&inputs, &JsValue::from_str("forEach")) {
            Ok(f) => f,
            Err(_) => {
                status_handler.borrow_mut()("MIDI inputs are not iterable".to_string());
                return;
            }
        };
        let Some(for_each_fn) = for_each.dyn_ref::<js_sys::Function>() else {
            status_handler.borrow_mut()("MIDI inputs are not iterable".to_string());
            return;
        };

        let count = Rc::new(Cell::new(0usize));
        let count_inner = count.clone();
        let handler_inner = note_handler.clone();
        // Map.forEach callback: (value=input, key, map) — input comes first.
        let cb: Closure<dyn FnMut(JsValue, JsValue, JsValue)> = Closure::new(move |input: JsValue, _key: JsValue, _map: JsValue| {
            count_inner.set(count_inner.get() + 1);
            let handler = handler_inner.clone();
            let onmidimessage: Closure<dyn FnMut(JsValue)> = Closure::new(move |event: JsValue| {
                let data = match js_sys::Reflect::get(&event, &JsValue::from_str("data")) {
                    Ok(d) => d,
                    Err(_) => return,
                };
                let arr = js_sys::Uint8Array::new(&data);
                let bytes = arr.to_vec();
                if bytes.len() >= 3 {
                    handler.borrow_mut()(bytes[0], bytes[1], bytes[2]);
                } else if bytes.len() == 2 {
                    handler.borrow_mut()(bytes[0], bytes[1], 0);
                }
            });
            let _ = js_sys::Reflect::set(
                &input,
                &JsValue::from_str("onmidimessage"),
                onmidimessage.as_ref(),
            );
            onmidimessage.forget();
        });
        let _ = for_each_fn.call1(&inputs, cb.as_ref());
        cb.forget();

        let n = count.get();
        if n == 0 {
            status_handler.borrow_mut()(
                "No MIDI devices found — plug in a keyboard and press Enable again. (Browsers require HTTPS/localhost.)"
                    .to_string(),
            );
        } else {
            status_handler.borrow_mut()(format!("Listening to {} MIDI input(s) — play your keyboard!", n));
        }
    });
}
