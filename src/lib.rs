use std::io::Cursor;
use std::ptr;

#[repr(C)]
pub struct FfiBuffer {
    pub ptr: *mut u8,
    pub len: usize,
    pub cap: usize,
}

impl FfiBuffer {
    fn from_vec(mut v: Vec<u8>) -> Self {
        let buf = FfiBuffer {
            ptr: v.as_mut_ptr(),
            len: v.len(),
            cap: v.capacity(),
        };
        std::mem::forget(v);
        buf
    }
}

#[inline]
fn slice_from_ptr<'a>(data_ptr: *const u8, data_len: usize) -> Option<&'a [u8]> {
    if data_ptr.is_null() || data_len == 0 {
        return None;
    }
    // Safety: caller guarantees the pointer/len are valid for read
    unsafe { Some(std::slice::from_raw_parts(data_ptr, data_len)) }
}

#[unsafe(no_mangle)]
pub extern "C" fn image_to_webp(data_ptr: *const u8, data_len: usize) -> FfiBuffer {
    // Default error return
    let err = FfiBuffer { ptr: ptr::null_mut(), len: 0, cap: 0 };

    let Some(bytes) = slice_from_ptr(data_ptr, data_len) else {
        return err;
    };

    // Decode image from memory
    let img = match image::load_from_memory(bytes) {
        Ok(img) => img,
        Err(_) => return err,
    };

    // Encode to WEBP with default settings
    let mut out = Vec::with_capacity((bytes.len().max(1024)) / 2);
    let mut cursor = Cursor::new(&mut out);
    if image::DynamicImage::write_to(&img, &mut cursor, image::ImageFormat::WebP).is_err() {
        return err;
    }

    FfiBuffer::from_vec(out)
}

#[unsafe(no_mangle)]
pub extern "C" fn image_shrink_to_webp(
    data_ptr: *const u8,
    data_len: usize,
    shrink_percent: f32,
) -> FfiBuffer {
    let err = FfiBuffer { ptr: ptr::null_mut(), len: 0, cap: 0 };

    let Some(bytes) = slice_from_ptr(data_ptr, data_len) else {
        return err;
    };

    let img = match image::load_from_memory(bytes) {
        Ok(img) => img,
        Err(_) => return err,
    };

    use image::GenericImageView;
    let (w, h) = img.dimensions();

    // Interpret shrink_percent as how much to reduce dimensions, clamped to [0, 100].
    // e.g., 25.0 => new size is 75% of original.
    let sp = shrink_percent.clamp(0.0, 100.0);
    let scale = (100.0 - sp) / 100.0;

    let new_w = (w as f32 * scale).round().max(1.0) as u32;
    let new_h = (h as f32 * scale).round().max(1.0) as u32;

    let resized = if new_w == w && new_h == h {
        img
    } else {
        image::DynamicImage::ImageRgba8(
            image::imageops::resize(&img, new_w, new_h, image::imageops::FilterType::Lanczos3),
        )
    };

    let mut out = Vec::with_capacity(bytes.len().min(1_000_000));
    let mut cursor = Cursor::new(&mut out);
    if image::DynamicImage::write_to(&resized, &mut cursor, image::ImageFormat::WebP).is_err() {
        return err;
    }

    FfiBuffer::from_vec(out)
}

/// Frees a buffer previously returned by this library.
/// Safe to call with a zero buffer (null/len 0/cap 0).
#[unsafe(no_mangle)]
pub extern "C" fn free_buffer(buf: FfiBuffer) {
    unsafe {
        if !buf.ptr.is_null() && buf.cap > 0 {
            let _ = Vec::from_raw_parts(buf.ptr, buf.len, buf.cap);
            // Vec drops here and memory is freed
        }
    }
}

/// Optional: zero a buffer in-place before freeing it (for sensitive data)
#[unsafe(no_mangle)]
pub extern "C" fn zero_and_free_buffer(buf: FfiBuffer) {
    unsafe {
        if !buf.ptr.is_null() && buf.cap > 0 {
            let mut v = Vec::from_raw_parts(buf.ptr, buf.len, buf.cap);
            for b in &mut v {
                *b = 0;
            }
            // drop frees
        }
    }
}
