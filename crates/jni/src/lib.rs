//! The bridge to `Native.java`: eight functions, all called from the main thread except `art`.

#![allow(non_snake_case)]
// Safety, for all of them: Java passes live handles from `create`, on the main thread, and arrays it owns.
#![allow(clippy::missing_safety_doc)]

use jni_sys::*;
use maze_core::{Bar, Island, art, settings};

type Env = *mut JNIEnv;

/// Calls a JNI function by name. Every one used here exists since JNI 1.2.
macro_rules! jni {
    ($env:expr, $name:ident $(, $arg:expr)*) => {
        ((**$env).$name.unwrap_unchecked())($env $(, $arg)*)
    };
}

/// The island or the side bar. Both take the same events and give the same kind of list.
enum Engine {
    Island(Box<Island>),
    Bar(Box<Bar>),
}

macro_rules! both {
    ($handle:expr, $e:ident => $call:expr) => {
        match engine($handle) {
            Engine::Island($e) => $call,
            Engine::Bar($e) => $call,
        }
    };
}

unsafe fn engine<'a>(handle: jlong) -> &'a mut Engine {
    // SAFETY: Java only passes handles from `create`, never after `destroy`, and only on the main thread.
    unsafe { &mut *(handle as *mut Engine) }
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
pub extern "system" fn Java_com_mazedev_island2_Native_create(
    _: Env,
    _: jclass,
    bar: jboolean,
) -> jlong {
    let engine = if bar != 0 {
        Engine::Bar(Box::default())
    } else {
        Engine::Island(Box::default())
    };
    Box::into_raw(Box::new(engine)) as jlong
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_mazedev_island2_Native_destroy(
    _: Env,
    _: jclass,
    handle: jlong,
) {
    unsafe { drop(Box::from_raw(handle as *mut Engine)) }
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
        both!(handle, e => e.event(now, kind, &text, &buf[..len]));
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
    unsafe { both!(handle, e => e.touch(now, action, x, y)) }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_mazedev_island2_Native_frame(
    env: Env,
    _: jclass,
    handle: jlong,
    now: jdouble,
    out: jintArray,
) -> jint {
    unsafe { copy_out(env, both!(handle, e => e.frame(now)), out) }
}

/// Reads the last frame again, after `frame` said the array was too small.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_mazedev_island2_Native_read(
    env: Env,
    _: jclass,
    handle: jlong,
    out: jintArray,
) -> jint {
    unsafe { copy_out(env, both!(handle, e => e.last_frame()), out) }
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

/// What a page says about itself for previews, such as `og:image`. Empty when it doesn't.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_mazedev_island2_Native_meta(
    env: Env,
    _: jclass,
    html: jstring,
    name: jstring,
) -> jstring {
    unsafe {
        let text: Vec<u16> = maze_core::web::meta(&string(env, html), &string(env, name))
            .encode_utf16()
            .collect();
        jni!(env, NewString, text.as_ptr(), text.len() as jsize)
    }
}

/// Where a page's `<link rel="...">` points, such as `manifest`.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_mazedev_island2_Native_link(
    env: Env,
    _: jclass,
    html: jstring,
    rel: jstring,
) -> jstring {
    unsafe {
        let text: Vec<u16> = maze_core::web::link(&string(env, html), &string(env, rel))
            .encode_utf16()
            .collect();
        jni!(env, NewString, text.as_ptr(), text.len() as jsize)
    }
}

/// Decodes an icon Android can't. Returns `width, height, pixels...`, or `0, start, end` for a PNG inside the data, or null.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_mazedev_island2_Native_icon(
    env: Env,
    _: jclass,
    data: jbyteArray,
    size: jint,
) -> jintArray {
    use maze_pictures::{Icon, decode};
    unsafe {
        let len = jni!(env, GetArrayLength, data);
        let mut bytes = vec![0i8; len as usize];
        jni!(env, GetByteArrayRegion, data, 0, len, bytes.as_mut_ptr());
        let bytes: Vec<u8> = bytes.into_iter().map(|b| b as u8).collect();
        let found = std::panic::catch_unwind(|| decode(&bytes, size.clamp(16, 512) as u32))
            .ok()
            .flatten();
        let out: Vec<i32> = match found {
            None => return std::ptr::null_mut(),
            Some(Icon::Png(r)) => vec![0, r.start as i32, r.end as i32],
            Some(Icon::Picture(p)) => [p.width as i32, p.height as i32]
                .into_iter()
                .chain(p.pixels.into_iter().map(|c| c as i32))
                .collect(),
        };
        let array = jni!(env, NewIntArray, out.len() as jsize);
        if !array.is_null() {
            jni!(
                env,
                SetIntArrayRegion,
                array,
                0,
                out.len() as jsize,
                out.as_ptr()
            );
        }
        array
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
