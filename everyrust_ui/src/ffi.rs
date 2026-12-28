use everyrust_core::App;
use serde::{Deserialize, Serialize};

use crate::diff::Tree;
use crate::effects::{Answered, EffectRequest, EffectResponse, Outstanding};
use crate::replay::{self, Recorder};
use crate::{
    Action, BackgroundTime, Link, Node, Patch, Phase, Theme, UiEffect, UiError, UiEvent, UiRuntime,
    Update, Width,
};

/// What the renderer receives after each call.
#[derive(Serialize)]
pub struct Reply {
    pub patches: Vec<Patch>,
    /// Work for the native side, to be started in this order.
    pub effects: Vec<EffectRequest>,
    pub error: Option<String>,
    /// Only with the whole UI, and only if the app has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<Theme>,
}

impl Reply {
    pub(crate) const fn error(error: String) -> Self {
        Self {
            patches: Vec::new(),
            effects: Vec::new(),
            error: Some(error),
            theme: None,
        }
    }

    pub(crate) fn to_json(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("a reply has only types that JSON supports")
    }
}

/// Connects an app to a native renderer, with JSON in both directions.
///
/// It accepts only apps that use [`UiEffect`], because the native side has to know
/// what to do with each effect. Most apps don't use this type directly, but through
/// [`export_app!`](crate::export_app).
pub struct Host<A: App> {
    ui: UiRuntime<A>,
    on_start: Option<A::Event>,
    on_width: Option<fn(Width) -> A::Event>,
    width: Width,
    on_phase: Option<fn(Phase) -> A::Event>,
    phase: Phase,
    on_online: Option<fn(bool) -> A::Event>,
    online: bool,
    on_link: Option<fn(Link) -> A::Event>,
    on_background: Option<fn(BackgroundTime) -> A::Event>,
    theme: Option<Theme>,
    pub(crate) outstanding: Outstanding,
    /// Only during development.
    pub(crate) recorder: Option<Recorder>,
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
            on_width: None,
            width: Width::default(),
            on_phase: None,
            phase: Phase::default(),
            on_online: None,
            online: true,
            on_link: None,
            on_background: None,
            theme: None,
            outstanding: Outstanding::default(),
            recorder: None,
        }
    }
}

impl<A> Host<A>
where
    A: App<ViewModel = Node<<A as App>::Event>, Effect = UiEffect>,
{
    /// Send `event` to the app before its UI is shown, for example to load data. It comes once,
    /// when the Rust code starts. That can also be without a window, when the platform gives the
    /// app time for work in the background. The [`Phase`] is then [`Phase::Background`] right
    /// after this event, until the user opens the app.
    #[must_use]
    pub fn on_start(mut self, event: A::Event) -> Self {
        self.on_start = Some(event);
        self
    }

    /// Send an event to the app when its window becomes [`Width::Wide`], or
    /// [`Width::Narrow`] again.
    #[must_use]
    pub fn on_width(mut self, event: fn(Width) -> A::Event) -> Self {
        self.on_width = Some(event);
        self
    }

    /// Send an event to the app when it goes to the [`Phase::Background`], and when it comes back.
    #[must_use]
    pub fn on_phase(mut self, event: fn(Phase) -> A::Event) -> Self {
        self.on_phase = Some(event);
        self
    }

    /// Send an event to the app when the device loses its network (`false`), and when it has one
    /// again (`true`). Each app starts as if it has one.
    #[must_use]
    pub fn on_online(mut self, event: fn(bool) -> A::Event) -> Self {
        self.on_online = Some(event);
        self
    }

    /// Send an event to the app when the user opens a [`Link`] to it.
    #[must_use]
    pub fn on_link(mut self, event: fn(Link) -> A::Event) -> Self {
        self.on_link = Some(event);
        self
    }

    /// Send an event to the app when the platform gives it time for work in the background, and
    /// when that time is over, with the name of that work. The plugin `everyrust_background` plans
    /// such work, and the app says when it is done.
    #[must_use]
    pub fn on_background(mut self, event: fn(BackgroundTime) -> A::Event) -> Self {
        self.on_background = Some(event);
        self
    }

    /// How the app looks. Without a theme, it looks as the platform has it.
    #[must_use]
    pub const fn theme(mut self, theme: Theme) -> Self {
        self.theme = Some(theme);
        self
    }

    /// The whole UI. A second call gives the UI again, but doesn't send the start
    /// event again.
    pub fn start(&mut self) -> Vec<u8> {
        self.begin().to_json()
    }

    /// Handle one [`UiEvent`]. A bad event gives a reply with an `error` and no
    /// patches.
    pub fn dispatch(&mut self, event: &[u8]) -> Vec<u8> {
        match read(event) {
            Ok(event) => self.handle(event),
            Err(error) => self.reply(Err(error)),
        }
        .to_json()
    }

    /// Handle the result of an effect that was in an earlier reply.
    pub fn resolve(&mut self, response: &[u8]) -> Vec<u8> {
        match read(response) {
            Ok(response) => self.respond(response),
            Err(error) => self.reply(Err(error)),
        }
        .to_json()
    }

    pub(crate) fn begin(&mut self) -> Reply {
        let effects = self
            .on_start
            .take()
            .map(|event| self.ui.send(event).effects)
            .unwrap_or_default();
        let patches = self.ui.start();
        Reply {
            theme: self.theme,
            ..self.reply(Ok(Update { patches, effects }))
        }
    }

    pub(crate) const fn tree(&self) -> &Tree<A::Event> {
        self.ui.tree()
    }

    pub(crate) fn handle(&mut self, event: UiEvent) -> Reply {
        let entry = self.recorder.as_ref();
        let entry = entry.and_then(|_| replay::entry(self.tree(), &event));
        let result = match event.action {
            Action::Resize { width } => Ok(self.resize(Width::of(width))),
            Action::Phase { foreground } => Ok(self.change_phase(if foreground {
                Phase::Foreground
            } else {
                Phase::Background
            })),
            Action::Online { online } => Ok(self.change_online(online)),
            Action::Link { url } => self.open(&url),
            Action::Background { name } => self.background(BackgroundTime::Started(name)),
            Action::BackgroundEnded { name } => self.background(BackgroundTime::Ended(name)),
            _ => self.ui.dispatch(event),
        };
        if let (Ok(_), Some(recorder), Some(entry)) = (&result, &mut self.recorder, entry) {
            recorder.push(entry);
        }
        self.reply(result)
    }

    /// Most changes of the size are not another [`Width`], and then nothing happens.
    fn resize(&mut self, width: Width) -> Update<UiEffect> {
        let is_new = std::mem::replace(&mut self.width, width) != width;
        let event = self.on_width.filter(|_| is_new);
        self.tell(event.map(|event| event(width)))
    }

    /// Android says it again when it creates the activity again.
    fn change_phase(&mut self, phase: Phase) -> Update<UiEffect> {
        let is_new = std::mem::replace(&mut self.phase, phase) != phase;
        let event = self.on_phase.filter(|_| is_new);
        self.tell(event.map(|event| event(phase)))
    }

    /// The platforms say it again for each new network.
    fn change_online(&mut self, online: bool) -> Update<UiEffect> {
        let is_new = std::mem::replace(&mut self.online, online) != online;
        let event = self.on_online.filter(|_| is_new);
        self.tell(event.map(|event| event(online)))
    }

    fn open(&mut self, url: &str) -> Result<Update<UiEffect>, UiError> {
        let link: Link = url
            .parse()
            .map_err(|error: crate::ParseLinkError| UiError::InvalidEvent(error.to_string()))?;
        Ok(self.tell(self.on_link.map(|event| event(link))))
    }

    /// Without the event, the platform would wait for an answer until its time is over.
    fn background(&mut self, time: BackgroundTime) -> Result<Update<UiEffect>, UiError> {
        let event = self.on_background.ok_or_else(|| {
            let (BackgroundTime::Started(name) | BackgroundTime::Ended(name)) = &time;
            UiError::InvalidEvent(format!(
                "the app has no `background` in `export_app!`, so it can't do \"{name}\""
            ))
        })?;
        Ok(self.ui.send(event(time)))
    }

    /// Send an event that doesn't come from the UI, if the app wants it.
    fn tell(&mut self, event: Option<A::Event>) -> Update<UiEffect> {
        event.map_or_else(
            || Update {
                patches: Vec::new(),
                effects: Vec::new(),
            },
            |event| self.ui.send(event),
        )
    }

    pub(crate) fn respond(&mut self, response: EffectResponse) -> Reply {
        let entry = self.recorder.as_mut();
        let entry = entry.and_then(|recorder| recorder.answered(&response));
        let result = self.answer(response);
        if let (Ok(_), Some(recorder), Some(entry)) = (&result, &mut self.recorder, entry) {
            recorder.push(entry);
        }
        self.reply(result)
    }

    fn answer(&mut self, response: EffectResponse) -> Result<Update<UiEffect>, UiError> {
        let id = response.id;
        match self.outstanding.answer(response) {
            Some(Answered::Http(mut request, result)) => self.ui.resolve(&mut request, result),
            Some(Answered::Storage(mut request, result)) => self.ui.resolve(&mut request, result),
            Some(Answered::SecureStorage(mut request, result)) => {
                self.ui.resolve(&mut request, result)
            }
            Some(Answered::Database(mut request, result)) => self.ui.resolve(&mut request, result),
            Some(Answered::Clock(mut request, now)) => self.ui.resolve(&mut request, now),
            Some(Answered::Message(mut request, is_pressed)) => {
                self.ui.resolve(&mut request, is_pressed)
            }
            Some(Answered::Plugin(mut request, result)) => self.ui.resolve(&mut request, result),
            None => return Err(UiError::UnknownEffect(id)),
        }
        .map_err(|_| UiError::UnknownEffect(id))
    }

    fn reply(&mut self, result: Result<Update<UiEffect>, UiError>) -> Reply {
        match result {
            Ok(update) => {
                let effects = self.outstanding.register(update.effects);
                if let Some(recorder) = &mut self.recorder {
                    recorder.asked(&effects);
                }
                Reply {
                    patches: update.patches,
                    effects,
                    error: None,
                    theme: None,
                }
            }
            Err(error) => Reply::error(error.to_string()),
        }
    }
}

fn read<'a, T: Deserialize<'a>>(json: &'a [u8]) -> Result<T, UiError> {
    serde_json::from_slice(json).map_err(|e| UiError::InvalidEvent(e.to_string()))
}

/// Export an app as the functions that the native renderers call.
///
/// These are C functions for Swift, and on Android also JNI functions for Kotlin. In a
/// browser, the app starts when its WebAssembly module is loaded, and draws itself in
/// the page.
///
/// Use it once, in a crate that is built as a `staticlib` or `cdylib`. The app
/// and its model need [`Default`], and the process has one instance of the app.
///
/// The app's type is enough. Add what you need, in this order:
///
/// ```ignore
/// export_app!(
///     Notes,
///     // The app receives this event first, for example to load data. It comes once when the
///     // Rust code starts, also without a window, such as for work in the background. Then the
///     // phase is `Background` right after it.
///     start = Event::Started,
///     // Tells the app if there is room for two things next to each other.
///     width = Event::WidthChanged,
///     // Tells the app when the user leaves it, and when they come back.
///     phase = Event::PhaseChanged,
///     // Tells the app when the device loses its network, and when it has one again.
///     online = Event::OnlineChanged,
///     // The user opened a link to the app.
///     link = Event::LinkOpened,
///     // The platform gives the app time for work in the background, with `everyrust_background`,
///     // or that time is over.
///     background = Event::Background,
///     // The look of the app.
///     theme = theme::theme(),
/// );
/// ```
///
/// The functions are declared in `swift/EveryrustUI/Sources/EveryrustFFI`, and in
/// `RustTransport.kt` in `android/everyrust-ui`.
#[macro_export]
macro_rules! export_app {
    (
        $app:ty
        $(, start = $on_start:expr)?
        $(, width = $on_width:expr)?
        $(, phase = $on_phase:expr)?
        $(, online = $on_online:expr)?
        $(, link = $on_link:expr)?
        $(, background = $on_background:expr)?
        $(, theme = $theme:expr)?
        $(,)?
    ) => {
        #[allow(unsafe_code)]
        mod __everyrust_export {
            use super::*;

            fn new_host() -> $crate::Host<$app> {
                $crate::Host::default()
                    $(.on_start($on_start))?
                    $(.on_width($on_width))?
                    $(.on_phase($on_phase))?
                    $(.on_online($on_online))?
                    $(.on_link($on_link))?
                    $(.on_background($on_background))?
                    $(.theme($theme))?
            }

            #[cfg(target_arch = "wasm32")]
            #[$crate::wasm_bindgen::prelude::wasm_bindgen(
                start,
                wasm_bindgen = $crate::wasm_bindgen
            )]
            pub fn everyrust_run() {
                $crate::web::run(new_host(), env!("CARGO_PKG_NAME"), cfg!(debug_assertions));
            }

            #[cfg(not(target_arch = "wasm32"))]
            mod native {
                use super::*;
                use ::std::sync::{LazyLock, Mutex, MutexGuard};

                static HOST: LazyLock<Mutex<$crate::Host<$app>>> =
                    LazyLock::new(|| Mutex::new(new_host()));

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

                /// Which app this is, so that a development server can't take the place of
                /// another one.
                #[unsafe(no_mangle)]
                pub extern "C" fn everyrust_name() -> EveryrustBytes {
                    env!("CARGO_CRATE_NAME").as_bytes().to_vec().into()
                }

                /// For `everyrust dev`, which builds the app without optimisations.
                ///
                /// # Safety
                ///
                /// `data` has to point to `len` bytes that stay valid during the call.
                #[cfg(debug_assertions)]
                #[unsafe(no_mangle)]
                pub unsafe extern "C" fn everyrust_develop(
                    data: *const u8,
                    len: usize,
                ) -> EveryrustBytes {
                    // SAFETY: the caller promises that the bytes are valid.
                    let request = unsafe { slice(data, len) };
                    let develop = std::panic::AssertUnwindSafe(|| host().develop(request));
                    // The message is in the terminal by now. The server sees that this process
                    // ends, and starts another one.
                    let Ok(answer) = std::panic::catch_unwind(develop) else {
                        std::process::exit(101)
                    };
                    answer.into()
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
        }
    };
}
