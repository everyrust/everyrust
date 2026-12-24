use everyrust_core::App;
use serde::{Deserialize, Serialize};

use crate::effects::{Answered, EffectRequest, EffectResponse, Outstanding};
use crate::{Node, Patch, UiEffect, UiError, UiEvent, UiRuntime, Update};

/// What the renderer receives after each call.
#[derive(Serialize)]
struct Reply {
    patches: Vec<Patch>,
    /// Work for the native side, to be started in this order.
    effects: Vec<EffectRequest>,
    error: Option<String>,
}

/// Connects an app to a native renderer, with JSON in both directions.
///
/// It accepts only apps that use [`UiEffect`], because the native side has to know
/// what to do with each effect. Most apps don't use this type directly, but through
/// [`export_app!`](crate::export_app).
pub struct Host<A: App> {
    ui: UiRuntime<A>,
    on_start: Option<A::Event>,
    outstanding: Outstanding,
}

impl<A> Default for Host<A>
where
    A: App + Default,
    A::Model: Default,
{
    fn default() -> Self {
        Self {
            ui: UiRuntime::default(),
            on_start: None,
            outstanding: Outstanding::default(),
        }
    }
}

impl<A> Host<A>
where
    A: App<ViewModel = Node<<A as App>::Event>, Effect = UiEffect>,
{
    /// Send `event` to the app before its UI is shown, for example to load data.
    #[must_use]
    pub fn on_start(mut self, event: A::Event) -> Self {
        self.on_start = Some(event);
        self
    }

    /// The whole UI. A second call gives the UI again, but doesn't send the start
    /// event again.
    pub fn start(&mut self) -> Vec<u8> {
        let effects = self
            .on_start
            .take()
            .map(|event| self.ui.send(event).effects)
            .unwrap_or_default();
        let patches = self.ui.start();
        self.reply(Ok(Update { patches, effects }))
    }

    /// Handle one [`UiEvent`]. A bad event gives a reply with an `error` and no
    /// patches.
    pub fn dispatch(&mut self, event: &[u8]) -> Vec<u8> {
        let result = read::<UiEvent>(event).and_then(|event| self.ui.dispatch(event));
        self.reply(result)
    }

    /// Handle the result of an effect that was in an earlier reply.
    pub fn resolve(&mut self, response: &[u8]) -> Vec<u8> {
        let result = read(response).and_then(|response| self.answer(response));
        self.reply(result)
    }

    fn answer(&mut self, response: EffectResponse) -> Result<Update<UiEffect>, UiError> {
        let id = response.id;
        match self.outstanding.answer(response) {
            Some(Answered::Http(mut request, result)) => self.ui.resolve(&mut request, result),
            Some(Answered::Storage(mut request, result)) => self.ui.resolve(&mut request, result),
            None => return Err(UiError::UnknownEffect(id)),
        }
        .map_err(|_| UiError::UnknownEffect(id))
    }

    fn reply(&mut self, result: Result<Update<UiEffect>, UiError>) -> Vec<u8> {
        let reply = match result {
            Ok(update) => Reply {
                patches: update.patches,
                effects: self.outstanding.register(update.effects),
                error: None,
            },
            Err(error) => Reply {
                patches: Vec::new(),
                effects: Vec::new(),
                error: Some(error.to_string()),
            },
        };
        serde_json::to_vec(&reply).expect("a reply has only types that JSON supports")
    }
}

fn read<'a, T: Deserialize<'a>>(json: &'a [u8]) -> Result<T, UiError> {
    serde_json::from_slice(json).map_err(|e| UiError::InvalidEvent(e.to_string()))
}

/// Export an app as the functions that the native renderers call: C functions for
/// Swift, and on Android also JNI functions for Kotlin.
///
/// Use it once, in a crate that is built as a `staticlib` or `cdylib`. The app
/// and its model need [`Default`], and the process has one instance of the app.
///
/// To load data when the app starts, add an event that the app then receives first:
/// `export_app!(Notes, Event::Started);`
///
/// The functions are declared in `swift/EveryrustUI/Sources/EveryrustFFI`, and in
/// `RustTransport.kt` in `android/everyrust-ui`.
#[macro_export]
macro_rules! export_app {
    ($app:ty $(, $on_start:expr)? $(,)?) => {
        #[allow(unsafe_code)]
        mod __everyrust_export {
            use super::*;
            use ::std::sync::{LazyLock, Mutex, MutexGuard};

            static HOST: LazyLock<Mutex<$crate::Host<$app>>> =
                LazyLock::new(|| Mutex::new($crate::Host::default()$(.on_start($on_start))?));

            fn host() -> MutexGuard<'static, $crate::Host<$app>> {
                HOST.lock().expect("the app panicked earlier")
            }

            /// Bytes owned by Rust. Give them back with `everyrust_free`.
            #[repr(C)]
            pub struct EveryrustBytes {
                data: *mut u8,
                len: usize,
            }

            impl From<Vec<u8>> for EveryrustBytes {
                fn from(bytes: Vec<u8>) -> Self {
                    let bytes = Box::leak(bytes.into_boxed_slice());
                    Self {
                        data: bytes.as_mut_ptr(),
                        len: bytes.len(),
                    }
                }
            }

            #[unsafe(no_mangle)]
            pub extern "C" fn everyrust_start() -> EveryrustBytes {
                host().start().into()
            }

            /// # Safety
            ///
            /// `data` has to point to `len` bytes that stay valid for `'a`.
            unsafe fn slice<'a>(data: *const u8, len: usize) -> &'a [u8] {
                if data.is_null() {
                    &[]
                } else {
                    // SAFETY: the caller promises that the bytes are valid.
                    unsafe { ::std::slice::from_raw_parts(data, len) }
                }
            }

            /// # Safety
            ///
            /// `data` has to point to `len` bytes that stay valid during the call.
            #[unsafe(no_mangle)]
            pub unsafe extern "C" fn everyrust_dispatch(
                data: *const u8,
                len: usize,
            ) -> EveryrustBytes {
                // SAFETY: the caller promises that the bytes are valid.
                host().dispatch(unsafe { slice(data, len) }).into()
            }

            /// # Safety
            ///
            /// `data` has to point to `len` bytes that stay valid during the call.
            #[unsafe(no_mangle)]
            pub unsafe extern "C" fn everyrust_resolve(
                data: *const u8,
                len: usize,
            ) -> EveryrustBytes {
                // SAFETY: the caller promises that the bytes are valid.
                host().resolve(unsafe { slice(data, len) }).into()
            }

            /// # Safety
            ///
            /// `bytes` has to come from one of the functions above, and must not
            /// be used or freed again.
            #[unsafe(no_mangle)]
            pub unsafe extern "C" fn everyrust_free(bytes: EveryrustBytes) {
                // SAFETY: `From<Vec<u8>>` made the pointer from a boxed slice of
                // this length, and the caller gives up ownership.
                drop(unsafe {
                    Box::from_raw(::std::ptr::slice_from_raw_parts_mut(bytes.data, bytes.len))
                });
            }

            #[cfg(target_os = "android")]
            mod android {
                use super::host;
                use $crate::jni::{
                    JNIEnv,
                    objects::{JByteArray, JObject},
                };

                // If JNI fails, a Java exception is pending. It is thrown when the
                // function returns, so the null array is never used.
                #[unsafe(no_mangle)]
                pub extern "system" fn Java_com_everyrust_ui_RustTransport_start<'l>(
                    env: JNIEnv<'l>,
                    _this: JObject<'l>,
                ) -> JByteArray<'l> {
                    env.byte_array_from_slice(&host().start()).unwrap_or_default()
                }

                #[unsafe(no_mangle)]
                pub extern "system" fn Java_com_everyrust_ui_RustTransport_dispatch<'l>(
                    env: JNIEnv<'l>,
                    _this: JObject<'l>,
                    event: JByteArray<'l>,
                ) -> JByteArray<'l> {
                    let Ok(event) = env.convert_byte_array(&event) else {
                        return JByteArray::default();
                    };
                    env.byte_array_from_slice(&host().dispatch(&event))
                        .unwrap_or_default()
                }

                #[unsafe(no_mangle)]
                pub extern "system" fn Java_com_everyrust_ui_RustTransport_resolve<'l>(
                    env: JNIEnv<'l>,
                    _this: JObject<'l>,
                    response: JByteArray<'l>,
                ) -> JByteArray<'l> {
                    let Ok(response) = env.convert_byte_array(&response) else {
                        return JByteArray::default();
                    };
                    env.byte_array_from_slice(&host().resolve(&response))
                        .unwrap_or_default()
                }
            }
        }
    };
}
