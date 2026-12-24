//! What the Android app calls. The other half of every function here is in `Line.kt`, with the same name.
//!
//! There is one line for the whole app. It stays when the person turns the phone or leaves for a moment.
#![cfg(target_os = "android")]

use jni::objects::{JByteArray, JClass, JObject, JObjectArray, JString};
use jni::sys::jint;
use jni::JNIEnv;
use prometheus_line::{new_secret, Guest, Ticket, Ways};
use std::sync::OnceLock;
use tokio::runtime::{Builder, Runtime};

struct Line {
    runtime: Runtime,
    phone: Guest,
}

static LINE: OnceLock<Line> = OnceLock::new();

/// Opens the line and says at which port of this phone the PC now answers, or 0 when that is not possible.
#[no_mangle]
pub extern "system" fn Java_app_prometheus_phone_Line_open<'a>(env: JNIEnv<'a>, _: JClass<'a>, app: JObject<'a>, secret: JByteArray<'a>, port: jint) -> jint {
    let line = LINE.get().map_or_else(|| begin(&env, &app, &secret, port as u16), Some);
    line.map_or(0, |l| l.phone.port().into())
}

fn begin(env: &JNIEnv, app: &JObject, secret: &JByteArray, port: u16) -> Option<&'static Line> {
    let secret: [u8; 32] = env.convert_byte_array(secret).ok()?.try_into().ok()?;
    let vm = env.get_java_vm().ok()?;
    let app = env.new_global_ref(app).ok()?;
    // Android only tells the names of its DNS servers to those who ask through Java.
    // SAFETY: there is one JavaVM for as long as the app runs, and `app` is never let go, see `forget`.
    unsafe { iroh::dns::install_android_jni_context(vm.get_java_vm_pointer().cast(), app.as_raw().cast()) };
    std::mem::forget(app);
    let runtime = Builder::new_multi_thread().worker_threads(2).enable_all().build().ok()?;
    let phone = runtime.block_on(Guest::open(&Ways::Everywhere, &secret, port)).ok()?;
    Some(LINE.get_or_init(|| Line { runtime, phone }))
}

/// Chooses the PC, in the words of `read`, or none.
#[no_mangle]
pub extern "system" fn Java_app_prometheus_phone_Line_goTo<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, place: JString<'a>) {
    let place = (!place.is_null()).then(|| words(&mut env, &place)?.parse().ok()).flatten();
    if let Some(line) = LINE.get() {
        line.runtime.block_on(line.phone.go_to(place));
    }
}

/// The phone is on another network than before.
#[no_mangle]
pub extern "system" fn Java_app_prometheus_phone_Line_moved(_: JNIEnv, _: JClass) {
    if let Some(line) = LINE.get() {
        line.runtime.spawn(line.phone.moved());
    }
}

/// The phone was asleep, so nobody knows whether the PC still listens. The next question calls it again.
/// It waits until that is done, because a little later it would end the very call that a new code asks for.
#[no_mangle]
pub extern "system" fn Java_app_prometheus_phone_Line_afresh(_: JNIEnv, _: JClass) {
    if let Some(line) = LINE.get() {
        line.runtime.block_on(line.phone.afresh());
    }
}

/// A new secret for this phone. Its public half is the name that the PC knows the phone by.
#[no_mangle]
pub extern "system" fn Java_app_prometheus_phone_Line_secret<'a>(env: JNIEnv<'a>, _: JClass<'a>) -> JByteArray<'a> {
    env.byte_array_from_slice(&new_secret()).unwrap_or_default()
}

/// What a scanned code says: the place of the PC, and the code that lets this phone in. Null for other codes.
#[no_mangle]
pub extern "system" fn Java_app_prometheus_phone_Line_read<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, scanned: JString<'a>) -> JObjectArray<'a> {
    let mut read = || {
        let ticket: Ticket = words(&mut env, &scanned)?.parse().ok()?;
        let both = env.new_object_array(2, "java/lang/String", JObject::null()).ok()?;
        for (at, text) in [ticket.place.to_string(), ticket.code].into_iter().enumerate() {
            let text = env.new_string(text).ok()?;
            env.set_object_array_element(&both, at as jint, text).ok()?;
        }
        Some(both)
    };
    read().unwrap_or_default()
}

fn words(env: &mut JNIEnv, text: &JString) -> Option<String> {
    Some(env.get_string(text).ok()?.into())
}
