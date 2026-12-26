//! The bridge to `Native.java`: eight functions, all called from the main thread except `art`.

#![allow(non_snake_case)]
// Safety, for all of them: Java passes live handles from `create`, on the main thread, and arrays it owns.
#![allow(clippy::missing_safety_doc)]

use jni_sys::*;
use maze_core::{Island, art, settings};

type Env = *mut JNIEnv;

/// Calls a JNI function by name. Every one used here exists since JNI 1.2.
macro_rules! jni {
    ($env:expr, $name:ident $(, $arg:expr)*) => {
        ((**$env).$name.unwrap_unchecked())($env $(, $arg)*)
    };
}

unsafe fn island<'a>(handle: jlong) -> &'a mut Island {
    // SAFETY: Java only passes handles from `create`, never after `destroy`, and only on the main thread.
    unsafe { &mut *(handle as *mut Island) }
}

/// UTF-16, so emoji survive (JNI's own UTF-8 variant mangles them).
unsafe fn string(env: Env, s: jstring) -> String {
    unsafe {
        if s.is_null() {
            return String::new();
        }
        let len = jni!(env, GetStringLength, s) as usize;
        let mut chars = vec![0u16; len];
        jni!(env, GetStringRegion, s, 0, len as jsize, chars.as_mut_ptr());
        String::from_utf16_lossy(&chars)
    }
}

/// Copies the list out, or returns the size needed as a negative number.
unsafe fn copy_out(env: Env, list: &[i32], out: jintArray) -> jint {
    unsafe {
        let len = list.len() as jsize;
        if jni!(env, GetArrayLength, out) < len {
            return -len;
        }
        jni!(env, SetIntArrayRegion, out, 0, len, list.as_ptr());
        len
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_mazedev_island2_Native_create(_: Env, _: jclass) -> jlong {
    Box::into_raw(Box::new(Island::new())) as jlong
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_mazedev_island2_Native_destroy(
    _: Env,
    _: jclass,
    handle: jlong,
) {
    unsafe { drop(Box::from_raw(handle as *mut Island)) }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_mazedev_island2_Native_event(
    env: Env,
    _: jclass,
    handle: jlong,
    now: jdouble,
    kind: jint,
    text: jstring,
    nums: jdoubleArray,
) {
    unsafe {
        let text = string(env, text);
        let mut buf = [0f64; 16];
        let len = (jni!(env, GetArrayLength, nums) as usize).min(buf.len());
        jni!(
            env,
            GetDoubleArrayRegion,
            nums,
            0,
            len as jsize,
            buf.as_mut_ptr()
        );
        island(handle).event(now, kind, &text, &buf[..len]);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_mazedev_island2_Native_touch(
    _: Env,
    _: jclass,
    handle: jlong,
    now: jdouble,
    action: jint,
    x: jfloat,
    y: jfloat,
) {
    unsafe { island(handle).touch(now, action, x, y) }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_mazedev_island2_Native_frame(
    env: Env,
    _: jclass,
    handle: jlong,
    now: jdouble,
    out: jintArray,
) -> jint {
    unsafe { copy_out(env, island(handle).frame(now), out) }
}

/// Reads the last frame again, after `frame` said the array was too small.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_mazedev_island2_Native_read(
    env: Env,
    _: jclass,
    handle: jlong,
    out: jintArray,
) -> jint {
    unsafe { copy_out(env, island(handle).last_frame(), out) }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_mazedev_island2_Native_schema(
    env: Env,
    _: jclass,
) -> jstring {
    let text: Vec<u16> = settings::schema().encode_utf16().collect();
    unsafe { jni!(env, NewString, text.as_ptr(), text.len() as jsize) }
}

/// A web page's title and icon addresses, one per line.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_mazedev_island2_Native_page(
    env: Env,
    _: jclass,
    html: jstring,
) -> jstring {
    unsafe {
        let text: Vec<u16> = maze_core::web::page(&string(env, html))
            .encode_utf16()
            .collect();
        jni!(env, NewString, text.as_ptr(), text.len() as jsize)
    }
}

/// Blurs the pixels in place and returns the accent colour.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_mazedev_island2_Native_art(
    env: Env,
    _: jclass,
    pixels: jintArray,
    width: jint,
    height: jint,
) -> jint {
    unsafe {
        let len = jni!(env, GetArrayLength, pixels);
        if width <= 0 || height <= 0 || len < width.saturating_mul(height) {
            return -1;
        }
        let mut buf = vec![0u32; len as usize];
        jni!(
            env,
            GetIntArrayRegion,
            pixels,
            0,
            len,
            buf.as_mut_ptr().cast()
        );
        let accent = art::accent(&buf);
        art::blur(
            &mut buf,
            width as usize,
            height as usize,
            (width as usize / 10).max(1),
        );
        jni!(env, SetIntArrayRegion, pixels, 0, len, buf.as_ptr().cast());
        accent as jint
    }
}
