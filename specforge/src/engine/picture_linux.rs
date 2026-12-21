//! Decode only in-memory PNG, JPEG and BMP images. Check the dimensions before
//! invoking GdkPixbuf, and select the decoder explicitly (no format autodetection).
use super::{Image, PIXELS, Res, TEX};
use std::ffi::{c_char,c_void};
use std::ptr::null_mut;

type Handle = *mut c_void;

#[link(name="libgdk_pixbuf-2.0.so.0",kind="dylib",modifiers="+verbatim")]
extern "C" {
    fn gdk_pixbuf_loader_new_with_type(name:*const c_char,error:Handle) -> Handle;
    fn gdk_pixbuf_loader_write(loader:Handle,bytes:*const u8,n:usize,error:Handle) -> i32;
    fn gdk_pixbuf_loader_close(loader:Handle,error:Handle) -> i32;
    fn gdk_pixbuf_loader_get_pixbuf(loader:Handle) -> Handle;
    fn gdk_pixbuf_get_width(image:Handle) -> i32;
    fn gdk_pixbuf_get_height(image:Handle) -> i32;
    fn gdk_pixbuf_get_rowstride(image:Handle) -> i32;
    fn gdk_pixbuf_get_n_channels(image:Handle) -> i32;
    fn gdk_pixbuf_get_bits_per_sample(image:Handle) -> i32;
    fn gdk_pixbuf_get_byte_length(image:Handle) -> usize;
    fn gdk_pixbuf_read_pixels(image:Handle) -> *const u8;
}
#[link(name="libgobject-2.0.so.0",kind="dylib",modifiers="+verbatim")]
extern "C" { fn g_object_unref(object:Handle); }
struct Loader(Handle);
impl Drop for Loader {
    fn drop(&mut self) {
        // SAFETY: 'new_with_type' returns one owned reference.
        unsafe { g_object_unref(self.0) }
    }
}

fn jpeg_dimensions(data:&[u8]) -> Option<(u32,u32)> {
    let mut tail = data.get(2..)?;
    while !tail.is_empty() {
        if tail[0]!=0xff {return None}
        while tail.first()==Some(&0xff) {tail=&tail[1..];}
        let (&marker,rest) = tail.split_first()?;
        if matches!(marker,0 | 0xd8..=0xda) {return None}
        let size=u16::from_be_bytes(rest.get(..2)?.try_into().ok()?) as usize;
        if size<2 {return None}
        let segment=rest.get(..size)?;
        if matches!(marker,0xc0..=0xc3) {
            let h=u16::from_be_bytes(segment.get(3..5)?.try_into().ok()?);
            let w=u16::from_be_bytes(segment.get(5..7)?.try_into().ok()?);
            return Some((w.into(),h.into()))
        }
        tail=rest.get(size..)?;
    }
    None
}

fn header(data:&[u8]) -> Res<(&'static [u8],u32,u32)> {
    let (kind,w,h):(&[u8],u32,u32) = if data.len()>=33 && data.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR") {
        (b"png\0",u32::from_be_bytes(data[16..20].try_into().unwrap()),u32::from_be_bytes(data[20..24].try_into().unwrap()))
    } else if data.starts_with(b"\xff\xd8") {
        let (w,h)=jpeg_dimensions(data).ok_or("JPEG 帧头无效")?;
        (b"jpeg\0",w,h)
    } else if data.len()>=26 && data.starts_with(b"BM") {
        let dib=u32::from_le_bytes(data[14..18].try_into().unwrap());
        match dib {
            12 => (b"bmp\0",u16::from_le_bytes([data[18],data[19]]).into(),u16::from_le_bytes([data[20],data[21]]).into()),
            40|52|56|108|124 => (b"bmp\0",u32::from_le_bytes(data[18..22].try_into().unwrap()),i32::from_le_bytes(data[22..26].try_into().unwrap()).unsigned_abs()),
            _ => return Err("BMP 头版本不受支持")
        }
    } else {
        return Err("图片不是 PNG、JPEG 或 BMP")
    };
    if !(1..=8192).contains(&w) || !(1..=8192).contains(&h) {return Err("图片尺寸超限")}
    Ok((kind,w,h))
}

pub(super) fn picture(data:&[u8]) -> Res<Image> {
    let (kind,w,h)=header(data)?;
    // SAFETY: the decoder is a hard-coded C string. The borrowed pixbuf stays
    // alive until the loader drops, and no mutable access occurs after close.
    unsafe {
        let ptr=gdk_pixbuf_loader_new_with_type(kind.as_ptr().cast(),null_mut());
        if ptr.is_null(){return Err("系统缺少对应的 GdkPixbuf 解码器")}
        let loader=Loader(ptr);
        let written=gdk_pixbuf_loader_write(loader.0,data.as_ptr(),data.len(),null_mut());
        let closed=gdk_pixbuf_loader_close(loader.0,null_mut());
        if written==0 || closed==0 {return Err("图片解码失败")}
        let image=gdk_pixbuf_loader_get_pixbuf(loader.0);
        if image.is_null() || gdk_pixbuf_get_width(image)!=w as i32 || gdk_pixbuf_get_height(image)!=h as i32 {
            return Err("图片解码尺寸与文件头不匹配")
        }
        let stride=gdk_pixbuf_get_rowstride(image);
        let channels=gdk_pixbuf_get_n_channels(image);
        if !matches!(channels,3|4) || stride<channels*w as i32 || gdk_pixbuf_get_bits_per_sample(image)!=8 {
            return Err("图片解码通道异常")
        }
        let (stride,channels)=(stride as usize,channels as usize);
        let size=stride.checked_mul(h as usize-1).and_then(|n|n.checked_add(w as usize*channels)).ok_or("图片行数溢出")?;
        let pixels=gdk_pixbuf_read_pixels(image);
        if pixels.is_null() || size>gdk_pixbuf_get_byte_length(image) || size>256*1024*1024 {return Err("图片缓冲区异常")}
        let bytes=std::slice::from_raw_parts(pixels,size);
        let mut rgba=Vec::with_capacity(PIXELS);
        // Match the native Windows cooker, including sample locations and row order.
        for y in 0..TEX {
            let row=y*h as usize/TEX*stride;
            for x in 0..TEX {
                let i=row+x*w as usize/TEX*channels;
                rgba.extend_from_slice(&bytes[i..i+3]);
                rgba.push(if channels==4{bytes[i+3]}else{255});
            }
        }
        Ok(Image{w,h,rgba})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pixel_layout_is_rgba_top_down() {
        let bytes=crate::engine::capture::png(1,2,&[255,0,0,255,0,255,0,255]);
        let img=picture(&bytes).unwrap();
        assert_eq!((img.w,img.h,img.rgba.len()),(1,2,PIXELS));
        assert_eq!(img.rgba[..4],[0,255,0,255]);
        assert_eq!(img.rgba[PIXELS-4..],[255,0,0,255]);
    }
    #[test]
    fn malformed_and_oversized_images_fail_before_decode() {
        let mut png=crate::engine::capture::png(1,1,&[0,0,0,255]);
        png[16..20].copy_from_slice(&8193u32.to_be_bytes());
        assert!(header(&png).is_err());
        for b in [&b"<svg/>"[..],b"\xff\xd8\xff\xe0\0\0",b"BM",b"\xff\xd8\xff"] {
            assert!(header(b).is_err());
        }
    }
}
