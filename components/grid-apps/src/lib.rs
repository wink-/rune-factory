#![forbid(unsafe_code)]
#[cfg(target_arch = "wasm32")]
mod web {
    use rune::{AppHandle, AppSpec};
    use rune_grid::{VirtualGrid, view};
    use std::cell::RefCell;
    use wasm_bindgen::prelude::*;
    struct Session {
        app: AppHandle<VirtualGrid>,
        inspect: bool,
    }
    thread_local! { static SESSION: RefCell<Option<Session>> = const {RefCell::new(None)}; }
    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace=window,js_name=gridFrame)]
        fn frame(value: &str);
        #[wasm_bindgen(js_namespace=window,js_name=gridIntent)]
        fn intent(value: &str);
        #[wasm_bindgen(js_namespace=window,js_name=gridInspection)]
        fn inspected(id: u32, value: &str);
    }
    #[wasm_bindgen]
    pub fn mount(input: &str) -> Result<(), JsValue> {
        start(input, false)
    }
    #[wasm_bindgen]
    pub fn mount_inspected(input: &str) -> Result<(), JsValue> {
        start(input, true)
    }
    fn start(input: &str, observe: bool) -> Result<(), JsValue> {
        let init = serde_json::from_str(input).map_err(|e| JsValue::from_str(&e.to_string()))?;
        let mut grid = VirtualGrid::new(init).map_err(|e| JsValue::from_str(&e))?;
        grid.observe(observe);
        // Chart commands carry their own target. Row edits need the new selection
        // from the next snapshot, especially when double-clicking an unselected row.
        grid.on_intent(|action| {
            if action["id"] == "chart" {
                intent(&action.to_string());
            }
        });
        let app = AppSpec::new(
            "Rune Factory",
            (1440., 900.),
            || unreachable!("state provided by host"),
            view,
        )
        .with_state(grid);
        SESSION.with_borrow_mut(|s| {
            *s = Some(Session {
                app: app.handle(),
                inspect: observe,
            })
        });
        let mut last = String::new();
        app.on_frame_drawn(move |rt| {
            let next = VirtualGrid::snapshot(rt).to_string();
            if last != next {
                frame(&next);
                last = next;
            }
        })
        .run();
        Ok(())
    }
    #[wasm_bindgen]
    pub fn request_inspection(id: u32) -> bool {
        SESSION.with_borrow(|session| {
            let Some(Session { app, inspect: true }) = session else {
                return false;
            };
            // Read on the UI thread even if the last command caused no redraw.
            app.update_if(move |grid, _| {
                inspected(id, &grid.inspect().to_string());
                false
            });
            true
        })
    }
    #[wasm_bindgen]
    pub fn deliver(input: &str) -> Result<(), JsValue> {
        let msg = serde_json::from_str(input).map_err(|e| JsValue::from_str(&e.to_string()))?;
        SESSION.with_borrow(|h| {
            if let Some(Session { app, .. }) = h {
                app.update(move |s, tx| {
                    if let Err(e) = s.apply(msg, tx) {
                        s.notice(e);
                    }
                });
            }
        });
        Ok(())
    }
}
