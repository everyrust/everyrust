use everyrust_core::App;
use serde::Serialize;

use crate::{Node, Patch, UiEffect, UiError, UiEvent, UiRuntime};

/// What the renderer receives after each call.
#[derive(Serialize)]
struct Reply {
    patches: Vec<Patch>,
    error: Option<String>,
}

impl Reply {
    fn to_json(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("a reply has only types that JSON supports")
    }
}

/// Connects an app to a native renderer, with JSON in both directions.
///
/// It accepts only apps that use [`UiEffect`], because it has nowhere to send
/// other effects yet. Most apps don't use this type directly, but through
/// [`export_app!`](crate::export_app).
pub struct Host<A: App> {
    ui: UiRuntime<A>,
}

impl<A> Default for Host<A>
where
    A: App + Default,
    A::Model: Default,
{
    fn default() -> Self {
        Self {
            ui: UiRuntime::default(),
        }
    }
}

impl<A> Host<A>
where
    A: App<ViewModel = Node<<A as App>::Event>, Effect = UiEffect>,
{
    pub fn start(&mut self) -> Vec<u8> {
        Reply {
            patches: self.ui.start(),
            error: None,
        }
        .to_json()
    }

    /// Handle one [`UiEvent`]. A bad event gives a reply with an `error` and no
    /// patches.
    pub fn dispatch(&mut self, event: &[u8]) -> Vec<u8> {
        let result = serde_json::from_slice::<UiEvent>(event)
            .map_err(|e| UiError::InvalidEvent(e.to_string()))
            .and_then(|event| self.ui.dispatch(event));
        match result {
            Ok(update) => Reply {
                patches: update.patches,
                error: None,
            },
            Err(error) => Reply {
                patches: Vec::new(),
                error: Some(error.to_string()),
            },
        }
        .to_json()
    }
}

/// Export an app as the functions that the native renderers call: C functions for
/// Swift, and on Android also JNI functions for Kotlin.
///
/// Use it once, in a crate that is built as a `staticlib` or `cdylib`. The app
/// and its model need [`Default`], and the process has one instance of the app.
///
/// The functions are declared in `swift/EveryrustUI/Sources/EveryrustFFI`, and in
/// `RustTransport.kt` in `android/everyrust-ui`.
#[macro_export]
macro_rules! export_app {
    ($app:ty) => {
        #[allow(unsafe_code)]
        mod __everyrust_export {
            use super::*;
            use ::std::sync::{LazyLock, Mutex};

            static HOST: LazyLock<Mutex<$crate::Host<$app>>> = LazyLock::new(Mutex::default);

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
                HOST.lock()
                    .expect("the app panicked earlier")
                    .start()
                    .into()
            }

            /// # Safety
            ///
            /// `data` has to point to `len` bytes that stay valid during the call.
            #[unsafe(no_mangle)]
            pub unsafe extern "C" fn everyrust_dispatch(
                data: *const u8,
                len: usize,
            ) -> EveryrustBytes {
                let event = if data.is_null() {
                    &[]
                } else {
                    // SAFETY: the caller promises that the bytes are valid.
                    unsafe { ::std::slice::from_raw_parts(data, len) }
                };
                HOST.lock()
                    .expect("the app panicked earlier")
                    .dispatch(event)
                    .into()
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
                use super::HOST;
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
                    let reply = HOST.lock().expect("the app panicked earlier").start();
                    env.byte_array_from_slice(&reply).unwrap_or_default()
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
                    let reply = HOST
                        .lock()
                        .expect("the app panicked earlier")
                        .dispatch(&event);
                    env.byte_array_from_slice(&reply).unwrap_or_default()
                }
            }
        }
    };
}
