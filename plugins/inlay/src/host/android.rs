//! Android: the kinds are Kotlin, behind one `Host` object (android/kotlin/…/Runtime.kt), called over JNI: once per
//! batch and once per measure, the bytes lent as direct buffers. How it fits together: docs/inlay-android.md.

use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use parallax::android::{
    jni::{
        JNIEnv, JavaVM, NativeMethod, errors,
        objects::{GlobalRef, JByteArray, JByteBuffer, JClass, JIntArray, JObject, JValue},
        sys::{jboolean, jfloat, jint, jlong},
    },
    jni_helpers::framed,
    with_activity, with_application,
};
use parallax::gpui::{
    App, Bounds, DevicePixels, LiveImage, LiveImageFrame, NativeView, Pixels, Size, Window, point,
    px, size,
};

use crate::Error;
use crate::host::{Message, SizeLimits};
use crate::kind::InlayKindSpec;
use crate::wire::{InlayId, Sent};

/// The Kotlin class, by its binary name.
const CLASS: &str = "io.github.xuckless.parallax.inlay.Host";

type Events = async_channel::Sender<Message>;

pub(crate) struct Host {
    events: Events,
    /// Made on first use, when a window (and so an Activity) exists. `None`: the app has no Kotlin of ours.
    kotlin: OnceCell<Option<Rc<Kotlin>>>,
    /// InlayKind → whether the app has its class.
    kinds: RefCell<HashMap<&'static str, bool>>,
    /// The views handed out, until Kotlin destroys them.
    views: RefCell<HashMap<InlayId, GlobalRef>>,
}

struct Kotlin {
    vm: JavaVM,
    host: GlobalRef,
    told: &'static ToldByKotlin,
}

/// Where Kotlin's calls go, from any thread. Never freed: a Kotlin object may call until the process ends.
struct ToldByKotlin {
    events: Events,
    /// The picture of each live view, for the glass over it.
    pictures_for_glass: Mutex<HashMap<InlayId, Arc<Mutex<PictureForGlass>>>>,
}

struct PictureForGlass {
    image: LiveImage,
    /// All of the view, in fractions of the frame it shows.
    whole: Bounds<f32>,
}

impl Kotlin {
    /// Loads `Host`, binds its native, makes the one instance.
    fn bind(events: &Events) -> Result<Self, String> {
        let told: &'static ToldByKotlin = Box::leak(Box::new(ToldByKotlin {
            events: events.clone(),
            pictures_for_glass: Mutex::default(),
        }));
        with_application(|env, application| {
            framed(env, |env| {
                // The app's class loader: JNI's FindClass from a native frame sees only the system classes.
                let loader = env
                    .call_method(
                        application,
                        "getClassLoader",
                        "()Ljava/lang/ClassLoader;",
                        &[],
                    )?
                    .l()?;
                let name = env.new_string(CLASS)?;
                let class = JClass::from(
                    env.call_method(
                        &loader,
                        "loadClass",
                        "(Ljava/lang/String;)Ljava/lang/Class;",
                        &[JValue::Object(&name)],
                    )?
                    .l()?,
                );
                // RegisterNatives, because a plugin rlib's `#[no_mangle]` symbols may be dropped from the app's library.
                env.register_native_methods(
                    &class,
                    &[
                        NativeMethod {
                            name: "nativeEmit".into(),
                            sig: "(JIII[B)V".into(),
                            fn_ptr: emit as *mut c_void,
                        },
                        NativeMethod {
                            name: "nativeShowPictureForGlass".into(),
                            sig: "(JILjava/nio/ByteBuffer;IIFFFF)Z".into(),
                            fn_ptr: show_picture_for_glass as *mut c_void,
                        },
                    ],
                )?;
                let host = env.new_object(
                    &class,
                    "(JLandroid/content/Context;)V",
                    &[
                        JValue::Long(std::ptr::from_ref(told) as jlong),
                        JValue::Object(application),
                    ],
                )?;
                Ok(Self {
                    vm: env.get_java_vm()?,
                    host: env.new_global_ref(host)?,
                    told,
                })
            })
        })
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
    }

    /// `f` with the main thread's env, in a local frame that clears a Java exception.
    fn call<T>(
        &self,
        f: impl FnOnce(&mut JNIEnv, &JObject) -> errors::Result<T>,
    ) -> errors::Result<T> {
        framed(&mut self.vm.get_env()?, |env| f(env, self.host.as_obj()))
    }
}

impl Host {
    pub fn new(events: Events) -> Self {
        Self {
            events,
            kotlin: OnceCell::new(),
            kinds: RefCell::default(),
            views: RefCell::default(),
        }
    }

    fn kotlin(&self) -> Option<&Rc<Kotlin>> {
        self.kotlin
            .get_or_init(|| match Kotlin::bind(&self.events) {
                Ok(kotlin) => Some(Rc::new(kotlin)),
                Err(error) => {
                    log::warn!("inlay: no Kotlin host ({error}): every inlay is its fallback");
                    None
                }
            })
            .as_ref()
    }

    pub fn supports(&self, spec: &InlayKindSpec) -> bool {
        if let Some(known) = self.kinds.borrow().get(spec.name) {
            return *known;
        }
        let supported = spec
            .android_class
            .zip(self.kotlin())
            .is_some_and(|(class, kotlin)| {
                kotlin
                    .call(|env, host| {
                        let class = env.new_string(class)?;
                        env.call_method(
                            host,
                            "supports",
                            "(Ljava/lang/String;)Z",
                            &[JValue::Object(&class)],
                        )?
                        .z()
                    })
                    .unwrap_or_else(|error| {
                        log::error!("inlay: {}: {error}", spec.name);
                        false
                    })
            });
        self.kinds.borrow_mut().insert(spec.name, supported);
        supported
    }

    pub fn create(
        &self,
        spec: &InlayKindSpec,
        id: InlayId,
        generation: u32,
        window: &mut Window,
        _: &mut App,
    ) -> Result<Option<NonNull<c_void>>, Error> {
        let (class, kotlin) = spec
            .android_class
            .zip(self.kotlin())
            .filter(|_| self.supports(spec))
            .ok_or(Error::NotSupportedOnThisTarget(spec.name))?;
        let failed = |why: String| Error::CreationFailed(spec.name, why);
        let view = with_activity(window, |env, activity| {
            framed(env, |env| {
                let class = env.new_string(class)?;
                let view = env
                    .call_method(
                        &kotlin.host,
                        "create",
                        "(Ljava/lang/String;IILandroid/app/Activity;)Landroid/view/View;",
                        &[
                            JValue::Object(&class),
                            JValue::Int(id as jint),
                            JValue::Int(generation as jint),
                            JValue::Object(activity),
                        ],
                    )?
                    .l()?;
                (!view.is_null())
                    .then(|| env.new_global_ref(view))
                    .transpose()
            })
        })
        .map_err(|error| failed(error.to_string()))?
        .map_err(|error| failed(error.to_string()))?;
        let Some(view) = view else {
            return Ok(None);
        };
        self.views.borrow_mut().insert(id, view);
        Ok(self.raw(id))
    }

    pub fn apply(&self, batch: &[u8]) {
        let Some(kotlin) = self.kotlin() else {
            return;
        };
        let destroyed = kotlin.call(|env, host| {
            let batch = lend(env, batch)?;
            let ids = JIntArray::from(
                env.call_method(
                    host,
                    "apply",
                    "(Ljava/nio/ByteBuffer;)[I",
                    &[JValue::Object(&batch)],
                )?
                .l()?,
            );
            if ids.is_null() {
                return Ok(Vec::new());
            }
            let mut destroyed = vec![0; env.get_array_length(&ids)? as usize];
            env.get_int_array_region(&ids, 0, &mut destroyed)?;
            Ok(destroyed)
        });
        let ids = match destroyed {
            Ok(ids) => ids,
            Err(error) => {
                log::error!("inlay: a batch failed: {error}");
                // Kotlin may have destroyed some of the batch's inlays before it threw, and their ids are lost with
                // the return value: ask which are still alive and let go of the rest. Rust has already dropped each
                // one it sent a destroy for, so nothing reads their references again.
                match kotlin.call(live_ids) {
                    Ok(live) => {
                        self.views.borrow_mut().retain(|id, _| live.contains(id));
                        locked(&kotlin.told.pictures_for_glass).retain(|id, _| live.contains(id));
                    }
                    Err(error) => {
                        log::error!(
                            "inlay: cannot tell which inlays a failed batch destroyed: {error}"
                        );
                    }
                }
                return;
            }
        };
        let mut views = self.views.borrow_mut();
        let mut pictures = locked(&kotlin.told.pictures_for_glass);
        for id in ids {
            views.remove(&(id as InlayId));
            pictures.remove(&(id as InlayId));
        }
    }

    pub fn measure(
        &self,
        spec: &InlayKindSpec,
        props: &[u8],
        limit: SizeLimits,
        window: &mut Window,
    ) -> Option<Size<Pixels>> {
        let (class, kotlin) = spec.android_class.zip(self.kotlin())?;
        // Views count device pixels, the engine logical ones.
        let scale = window.scale_factor();
        let device = |length: Option<Pixels>| {
            length.map_or(-1, |length| (length.as_f32() * scale).round() as jint)
        };
        let measured = with_activity(window, |env, activity| {
            framed(env, |env| {
                let class = env.new_string(class)?;
                let props = lend(env, props)?;
                env.call_method(
                    &kotlin.host,
                    "measure",
                    "(Ljava/lang/String;Ljava/nio/ByteBuffer;IILandroid/app/Activity;)J",
                    &[
                        JValue::Object(&class),
                        JValue::Object(&props),
                        JValue::Int(device(limit.width)),
                        JValue::Int(device(limit.height)),
                        JValue::Object(activity),
                    ],
                )?
                .j()
            })
        });
        let logical = |device: jlong| px(device as f32 / scale);
        match measured {
            Ok(Ok(packed)) => Some(size(logical(packed >> 32), logical(packed & 0xffff_ffff))),
            Ok(Err(error)) => {
                log::error!("inlay: measuring a {}: {error}", spec.name);
                None
            }
            Err(error) => {
                log::error!("inlay: measuring a {}: {error}", spec.name);
                None
            }
        }
    }

    /// Glass over `id`'s `view` refracts the pictures Kotlin takes of it (PictureForGlass.kt), for as long as there is
    /// glass over it.
    pub fn give_pictures_for_glass(&self, id: InlayId, view: &NativeView, cx: &mut App) {
        let Some(kotlin) = self.kotlin().cloned() else {
            return;
        };
        let image = LiveImage::new();
        view.set_picture_for_glass(Some(image.clone()), cx);
        let picture = PictureForGlass {
            image: image.clone(),
            whole: Bounds::default(),
        };
        locked(&kotlin.told.pictures_for_glass).insert(id, Arc::new(Mutex::new(picture)));
        view.on_picture_for_glass_wanted(move |wanted, _, _| {
            let (width, height) = match wanted {
                Some(wanted) => (wanted.size.width.0, wanted.size.height.0),
                None => {
                    image.clear();
                    (0, 0)
                }
            };
            let asked = kotlin.call(|env, host| {
                env.call_method(
                    host,
                    "wantPictureForGlass",
                    "(III)V",
                    &[
                        JValue::Int(id as jint),
                        JValue::Int(width),
                        JValue::Int(height),
                    ],
                )
                .map(drop)
            });
            if let Err(error) = asked {
                log::error!("inlay: no picture for the glass over an inlay: {error}");
            }
        });
    }

    /// The View, as a JNI global reference good until the inlay is destroyed.
    pub fn raw(&self, id: InlayId) -> Option<NonNull<c_void>> {
        NonNull::new(self.views.borrow().get(&id)?.as_raw().cast())
    }
}

/// Kotlin's `Host.liveIds`: every inlay it still has.
fn live_ids(env: &mut JNIEnv, host: &JObject) -> errors::Result<HashSet<InlayId>> {
    let ids = JIntArray::from(env.call_method(host, "liveIds", "()[I", &[])?.l()?);
    let mut live = vec![0; env.get_array_length(&ids)? as usize];
    env.get_int_array_region(&ids, 0, &mut live)?;
    Ok(live.into_iter().map(|id| id as InlayId).collect())
}

/// `bytes` as a direct `ByteBuffer`, for the length of one call: Kotlin's `WireReader` copies every value out of it.
fn lend<'local>(env: &mut JNIEnv<'local>, bytes: &[u8]) -> errors::Result<JByteBuffer<'local>> {
    // SAFETY: the bytes outlive the call the buffer is made for, which keeps no reader and, through a read-only view,
    // writes nothing (Wire.kt `WireReader`).
    unsafe { env.new_direct_byte_buffer(bytes.as_ptr().cast_mut(), bytes.len()) }
}

/// `Host.nativeEmit`: an event, on whatever thread it happened.
extern "system" fn emit(
    env: JNIEnv,
    _: JObject,
    engine: jlong,
    id: jint,
    generation: jint,
    index: jint,
    bytes: JByteArray,
) {
    // SAFETY: `engine` is what `Kotlin::bind` leaked for this, and it is Sync.
    let told = unsafe { &*(engine as *const ToldByKotlin) };
    match env.convert_byte_array(&bytes) {
        Ok(bytes) => {
            let sent = Sent {
                id: id as InlayId,
                generation: generation as u32,
                index: index as u16,
                bytes,
            };
            // Closed: the app is quitting, and nobody is left to hear it.
            told.events.try_send(Message::Event(sent)).ok();
        }
        Err(error) => log::error!("inlay: an event's bytes: {error}"),
    }
}

fn locked<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic while it was held left it whole: every change is one insert, remove or assignment.
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `Host.nativeShowPictureForGlass`: rows of premultiplied RGBA without padding, and the corners of all of the view in
/// fractions of them; null for no picture. Whether the picture changed.
#[allow(clippy::too_many_arguments)]
extern "system" fn show_picture_for_glass(
    env: JNIEnv,
    _: JObject,
    engine: jlong,
    id: jint,
    pixels: JByteBuffer,
    width: jint,
    height: jint,
    left: jfloat,
    top: jfloat,
    right: jfloat,
    bottom: jfloat,
) -> jboolean {
    // SAFETY: as in `emit`.
    let told = unsafe { &*(engine as *const ToldByKotlin) };
    let picture = locked(&told.pictures_for_glass)
        .get(&(id as InlayId))
        .cloned();
    // `None`: its view went while the copy was under way.
    let Some(picture) = picture else {
        return false.into();
    };
    let mut picture = locked(&picture);
    if pixels.is_null() {
        picture.image.clear();
        return false.into();
    }
    let (size, bytes_per_row) = (
        size(DevicePixels(width), DevicePixels(height)),
        width as u32 * 4,
    );
    let shown = env.get_direct_buffer_address(&pixels).map(|rgba| {
        // SAFETY: Kotlin's buffer holds at least the bitmap it copied into it, `width * height * 4` bytes, and it
        // neither writes nor frees it before this call returns.
        let rgba =
            unsafe { std::slice::from_raw_parts(rgba, width as usize * height as usize * 4) };
        let mut bgra = rgba.to_vec();
        for pixel in bgra.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        let whole = Bounds::from_corners(point(left, top), point(right, bottom));
        let same = picture.whole == whole
            && (picture.image.frame())
                .is_some_and(|(_, last)| last.rows() == Some((bgra.as_slice(), bytes_per_row)));
        if same {
            return Ok(false);
        }
        picture.whole = whole;
        LiveImageFrame::bgra8(size, bytes_per_row, bgra)
            .map(|frame| picture.image.show(frame.part(whole)))
            .map(|()| true)
    });
    match shown {
        Ok(Ok(changed)) => changed.into(),
        Ok(Err(error)) => {
            log::error!("inlay: a picture for glass: {error}");
            false.into()
        }
        Err(error) => {
            log::error!("inlay: a picture for glass: {error}");
            false.into()
        }
    }
}
