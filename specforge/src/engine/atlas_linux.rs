//! Rasterize the current chapter's glyphs into the same 32×32 atlas as WebGL.
use std::ffi::{c_char,c_void,CString};
type Cairo=*mut c_void;
#[repr(C)]
#[derive(Default)]
struct Extents { x:f64,y:f64,w:f64,h:f64,advance:f64,vertical:f64 }

#[link(name="libcairo.so.2",kind="dylib",modifiers="+verbatim")]
extern "C" {
    fn cairo_image_surface_create_for_data(data:*mut u8,format:i32,w:i32,h:i32,stride:i32)->Cairo;
    fn cairo_surface_status(surface:Cairo)->i32;
    fn cairo_surface_flush(surface:Cairo);
    fn cairo_surface_destroy(surface:Cairo);
    fn cairo_create(surface:Cairo)->Cairo;
    fn cairo_status(context:Cairo)->i32;
    fn cairo_destroy(context:Cairo);
    fn cairo_set_source_rgba(context:Cairo,r:f64,g:f64,b:f64,a:f64);
    fn cairo_select_font_face(context:Cairo,name:*const c_char,slant:i32,weight:i32);
    fn cairo_set_font_size(context:Cairo,size:f64);
    fn cairo_text_extents(context:Cairo,text:*const c_char,extents:*mut Extents);
    fn cairo_move_to(context:Cairo,x:f64,y:f64);
    fn cairo_show_text(context:Cairo,text:*const c_char);
}

pub fn atlas(chars:&[char])->Result<Vec<u8>,String>{
    let mut bytes=vec![0u8;2048*2048];
    // SAFETY: the buffer and NUL-terminated strings outlive their Cairo users.
    // Cairo owns neither the A8 backing storage nor any of the input strings.
    unsafe {
        let surface=cairo_image_surface_create_for_data(bytes.as_mut_ptr(),2,2048,2048,2048);
        if surface.is_null(){return Err("Cairo 无法分配字形图集".into())}
        let ctx=cairo_create(surface);
        if ctx.is_null(){cairo_surface_destroy(surface);return Err("Cairo 初始化失败".into())}
        cairo_select_font_face(ctx,c"Noto Sans CJK SC".as_ptr(),0,1);
        cairo_set_font_size(ctx,46.);
        cairo_set_source_rgba(ctx,1.,1.,1.,1.);
        for (i,ch) in chars.iter().take(1024).enumerate(){
            let Ok(text)=CString::new(ch.to_string()) else{continue};
            let mut ext=Extents::default();
            cairo_text_extents(ctx,text.as_ptr(),&mut ext);
            let x=(i%32*64+32) as f64-ext.advance*0.5;
            let y=(i/32*64+if ch.is_ascii(){48}else{49}) as f64;
            cairo_move_to(ctx,x.round(),y);
            cairo_show_text(ctx,text.as_ptr());
        }
        cairo_surface_flush(surface);
        let ok=cairo_status(ctx)==0&&cairo_surface_status(surface)==0;
        cairo_destroy(ctx);cairo_surface_destroy(surface);
        if !ok{return Err("无法绘制系统字体，请安装 Noto Sans CJK SC".into())}
    }
    Ok(bytes)
}

#[cfg(test)]mod tests {
    use super::*;
    #[test]fn cjk_and_latin_have_coverage(){
        let pix=atlas(&['A','风','望','原']).unwrap();
        for i in 0..4{
            assert!((0..64).any(|y|pix[y*2048+i*64..y*2048+i*64+64].iter().any(|&p|p>128)));
        }
    }
}
