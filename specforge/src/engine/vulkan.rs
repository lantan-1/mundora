//! Offscreen Vulkan backend for the Linux compiler. No window, display server,
//! swap chain or event loop. The same geometry and uniforms drive all players.
use super::{archive::{Assets,TEX},geo::{Geo,Vertex},hud::UiVertex,shaders};
use std::{mem::size_of_val,sync::mpsc,time::Duration};
use wgpu::{*,util::{DeviceExt,BufferInitDescriptor}};
#[path="atlas_linux.rs"] mod font;
const COLOR:TextureFormat=TextureFormat::Rgba8Unorm;
const DEPTH:TextureFormat=TextureFormat::Depth32Float;
const SHADOW:u32=2048;
const LEVELS:u32=7;
const SOURCE:&str=include_str!("../../art/shaders/voyager.wgsl");
type R<T>=Result<T,String>;

// Only these padding-free #[repr(C)] types may be sent directly to a GPU.
trait Packed:Copy {}
impl Packed for f32 {}
impl Packed for u32 {}
impl Packed for Vertex {}
impl Packed for UiVertex {}
fn bytes<T:Packed>(items:&[T])->&[u8] {
    // SAFETY: all implementations above consist entirely of initialized
    // packed floats and bytes. Vertex strides are checked in geo.rs / hud.rs.
    unsafe {std::slice::from_raw_parts(items.as_ptr().cast(),size_of_val(items))}
}
fn buffer<T:Packed>(device:&Device,name:&str,data:&[T],usage:BufferUsages)->Buffer {
    device.create_buffer_init(&BufferInitDescriptor{label:Some(name),contents:bytes(data),usage})
}
struct Batch {vertices:Buffer,indices:Buffer,count:u32}
impl Batch {
    fn new(d:&Device,g:&Geo)->Option<Self>{
        if g.idx.is_empty(){return None}
        Some(Self{
            vertices:buffer(d,"positions and materials",&g.verts,BufferUsages::VERTEX),
            indices:buffer(d,"triangles",&g.idx,BufferUsages::INDEX),
            count:g.idx.len() as u32,
        })
    }
    fn draw(&self,pass:&mut RenderPass<'_>,tile:u32){
        pass.set_vertex_buffer(0,self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..),IndexFormat::Uint32);
        pass.draw_indexed(0..self.count,0,tile..tile+1);
    }
}

struct Passes {
    shadow:RenderPipeline,sky:RenderPipeline,world:RenderPipeline,
    down:RenderPipeline,post:RenderPipeline,ui:RenderPipeline,
}
impl Passes {
    fn new(d:&Device)->Self {
        let shader=d.create_shader_module(ShaderModuleDescriptor{
            label:Some("Voyager"),source:ShaderSource::Wgsl(SOURCE.into()),
        });
        let world=[Some(VertexBufferLayout{
            array_stride:40,step_mode:VertexStepMode::Vertex,
            attributes:&vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x2,3=>Unorm8x4,4=>Unorm8x4],
        })];
        let ui=[Some(VertexBufferLayout{
            array_stride:20,step_mode:VertexStepMode::Vertex,
            attributes:&vertex_attr_array![0=>Float32x2,1=>Float32x2,2=>Unorm8x4],
        })];
        let make=|vs:&str,fs:Option<&str>,buffers:&[Option<VertexBufferLayout<'_>>],depth:Option<bool>|{
            let shadow=fs.is_none();
            let targets=[Some(ColorTargetState{
                format:COLOR,write_mask:ColorWrites::ALL,
                blend:(fs==Some("fs_ui")).then_some(BlendState::ALPHA_BLENDING),
            })];
            let depth_stencil=depth.map(|write|DepthStencilState{
                format:DEPTH,depth_write_enabled:Some(write),
                depth_compare:Some(if write{CompareFunction::LessEqual}else{CompareFunction::Always}),
                stencil:Default::default(),
                bias:if shadow{DepthBiasState{constant:2,slope_scale:1.3,clamp:0.}}else{Default::default()},
            });
            d.create_render_pipeline(&RenderPipelineDescriptor{
                label:Some(fs.unwrap_or(vs)),layout:None,
                vertex:VertexState{module:&shader,entry_point:Some(vs),buffers,compilation_options:Default::default()},
                primitive:PrimitiveState::default(),depth_stencil,multisample:Default::default(),
                fragment:fs.map(|entry|FragmentState{
                    module:&shader,entry_point:Some(entry),targets:&targets,compilation_options:Default::default(),
                }),multiview_mask:None,cache:None,
            })
        };
        Self{
            shadow:make("vs_shadow",None,&world,Some(true)),
            sky:make("vs_full",Some("fs_sky"),&[],Some(false)),
            world:make("vs_world",Some("fs_world"),&world,Some(true)),
            down:make("vs_full",Some("fs_down"),&[],None),
            post:make("vs_full",Some("fs_post"),&[],None),
            ui:make("vs_ui",Some("fs_ui"),&ui,None),
        }
    }
}
fn texture(d:&Device,label:&str,size:Extent3d,format:TextureFormat,levels:u32,usage:TextureUsages)->Texture{
    d.create_texture(&TextureDescriptor{
        label:Some(label),size,mip_level_count:levels,sample_count:1,dimension:TextureDimension::D2,
        format,usage,view_formats:&[],texture_binding_view_dimension:None,
    })
}
fn extent(width:u32,height:u32)->Extent3d{
    Extent3d{width,height,depth_or_array_layers:1}
}
fn view(tex:&Texture)->TextureView{tex.create_view(&TextureViewDescriptor::default())}
fn level(tex:&Texture,n:u32)->TextureView{
    tex.create_view(&TextureViewDescriptor{base_mip_level:n,mip_level_count:Some(1),..Default::default()})
}
fn depth(d:&Device,w:u32,h:u32)->TextureView{
    view(&texture(d,"depth",extent(w,h),DEPTH,1,TextureUsages::RENDER_ATTACHMENT|TextureUsages::TEXTURE_BINDING))
}
fn sampler(d:&Device,wrap:AddressMode,compare:Option<CompareFunction>)->Sampler{
    d.create_sampler(&SamplerDescriptor{
        address_mode_u:wrap,address_mode_v:wrap,address_mode_w:wrap,
        min_filter:FilterMode::Linear,mag_filter:FilterMode::Linear,mipmap_filter:MipmapFilterMode::Linear,
        compare,..Default::default()
    })
}
fn bind(d:&Device,p:&RenderPipeline,resources:&[(u32,BindingResource<'_>)])->BindGroup{
    let entries=resources.iter().map(|(binding,r)|BindGroupEntry{binding:*binding,resource:r.clone()}).collect::<Vec<_>>();
    d.create_bind_group(&BindGroupDescriptor{label:None,layout:&p.get_bind_group_layout(0),entries:&entries})
}
fn image(t:&TextureView)->BindingResource<'_>{BindingResource::TextureView(t)}
fn filter(s:&Sampler)->BindingResource<'_>{BindingResource::Sampler(s)}
fn color_attachment(target:&TextureView)->Option<RenderPassColorAttachment<'_>>{
    Some(RenderPassColorAttachment{view:target,depth_slice:None,resolve_target:None,
        ops:Operations{load:LoadOp::Clear(Color::BLACK),store:StoreOp::Store}})
}
fn depth_attachment(target:&TextureView)->Option<RenderPassDepthStencilAttachment<'_>>{
    Some(RenderPassDepthStencilAttachment{view:target,depth_ops:Some(Operations{
        load:LoadOp::Clear(1.),store:StoreOp::Store,
    }),stencil_ops:None})
}
fn screen(pass:&mut RenderPass<'_>,pipeline:&RenderPipeline,group:&BindGroup){
    pass.set_pipeline(pipeline);pass.set_bind_group(0,group,&[]);pass.draw(0..3,0..1);
}
fn check(scope:ErrorScopeGuard)->R<()>{
    match pollster::block_on(scope.pop()){
        Some(e)=>Err(e.to_string()),None=>Ok(()),
    }
}

// Static RGBA assets and the R8 glyph atlas are uploaded once per chapter.
// Always use power-of-two squares. The last few tiny font mips are unnecessary.
fn sampled(d:&Device,q:&Queue,label:&str,size:u32,channels:usize,layers:&[&[u8]],array:bool,levels:u32)->TextureView{
    let count=layers.len().max(1) as u32;
    let format=if channels==1{TextureFormat::R8Unorm}else{COLOR};
    let tex=texture(d,label,Extent3d{depth_or_array_layers:count,..extent(size,size)},format,levels,
        TextureUsages::TEXTURE_BINDING|TextureUsages::COPY_DST);
    for (i,&data) in layers.iter().enumerate(){
        let mut current=std::borrow::Cow::Borrowed(data);
        let mut n=size as usize;
        for mip in 0..levels{
            q.write_texture(TexelCopyTextureInfo{
                texture:&tex,mip_level:mip,origin:Origin3d{x:0,y:0,z:i as u32},aspect:TextureAspect::All,
            },&current,TexelCopyBufferLayout{offset:0,bytes_per_row:Some((n*channels) as u32),rows_per_image:None},
              extent(n as u32,n as u32));
            if mip+1==levels{break}
            let mut smaller=Vec::with_capacity(n*n*channels/4);
            for y in (0..n).step_by(2){
                for x in (0..n).step_by(2){
                    for k in 0..channels{
                        let a=(y*n+x)*channels+k;
                        let b=a+n*channels;
                        let sum=current[a] as u16+current[a+channels] as u16+
                                current[b] as u16+current[b+channels] as u16;
                        smaller.push(((sum+2)/4) as u8);
                    }
                }
            }
            n/=2;
            current=std::borrow::Cow::Owned(smaller);
        }
    }
    tex.create_view(&TextureViewDescriptor{
        dimension:Some(if array{TextureViewDimension::D2Array}else{TextureViewDimension::D2}),..Default::default()
    })
}

struct Chapter {model:Option<Batch>,world:BindGroup,ui:BindGroup}
struct Targets {
    w:u32,h:u32,pitch:u32,depth:TextureView,levels:Vec<TextureView>,down:Vec<BindGroup>,
    post:BindGroup,output:Texture,copy:Buffer,
}

/// Optional hardware timestamp capture. Query results are kept out of the
/// normal readback path until a caller explicitly enables timing.
struct Timing {
    queries: QuerySet,
    resolve: Buffer,
    readback: Buffer,
    period_ns: f32,
    enabled: bool,
}
impl Targets {
    fn new(g:&Gpu,w:u32,h:u32)->Self {
        let d=&g.device;
        let depth=depth(d,w,h);
        let color=texture(d,"scene",extent(w,h),COLOR,LEVELS,TextureUsages::TEXTURE_BINDING|TextureUsages::RENDER_ATTACHMENT);
        let levels=(0..LEVELS).map(|i|level(&color,i)).collect::<Vec<_>>();
        let down=levels.iter().take(LEVELS as usize-1).map(|v|{
            bind(d,&g.passes.down,&[(6,image(v)),(7,filter(&g.clamp))])
        }).collect();
        let post=bind(d,&g.passes.post,&[
            (0,g.frame.as_entire_binding()),(1,image(&g.noise)),(2,filter(&g.repeat)),
            (6,image(&view(&color))),(7,filter(&g.clamp)),(8,image(&depth)),
        ]);
        let output=texture(d,"final",extent(w,h),COLOR,1,TextureUsages::RENDER_ATTACHMENT|TextureUsages::COPY_SRC);
        let pitch=(w*4).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
        let copy=d.create_buffer(&BufferDescriptor{label:Some("PNG readback"),size:u64::from(pitch)*u64::from(h),
            usage:BufferUsages::COPY_DST|BufferUsages::MAP_READ,mapped_at_creation:false});
        Self{w,h,pitch,depth,levels,down,post,output,copy}
    }
}

pub struct Gpu {
    pub desc:String,pub software:bool,device:Device,queue:Queue,passes:Passes,frame:Buffer,
    noise:TextureView,shadow:TextureView,repeat:Sampler,clamp:Sampler,compare:Sampler,
    sky:BindGroup,sun:BindGroup,chapter:Option<Chapter>,targets:Option<Targets>,
    timing:Option<Timing>,last_gpu_ms:Option<f64>,
}
impl Gpu {
    pub fn new()->R<Self>{
        let mut desc=InstanceDescriptor::new_without_display_handle();
        desc.backends=Backends::VULKAN;
        let instance=Instance::new(desc);
        let adapter=pollster::block_on(instance.request_adapter(&RequestAdapterOptions{
            power_preference:PowerPreference::HighPerformance,..Default::default()
        })).map_err(|e|format!("没有可用的 Vulkan 设备 · {e}"))?;
        let info=adapter.get_info();
        let software=info.device_type==DeviceType::Cpu;
        let mut desc=format!("{} | {:?} | {:?}",info.name,info.backend,info.device_type);
        if !info.driver_info.is_empty(){desc.push_str(" | ");desc.push_str(&info.driver_info);}
        let timestamp_supported=adapter.features().contains(Features::TIMESTAMP_QUERY);
        let mut device_desc=DeviceDescriptor::default();
        if timestamp_supported { device_desc.required_features|=Features::TIMESTAMP_QUERY; }
        let (device,queue)=pollster::block_on(adapter.request_device(&device_desc))
            .map_err(|e|format!("Vulkan 设备初始化失败 · {e}"))?;
        let scope=device.push_error_scope(ErrorFilter::Validation);
        let passes=Passes::new(&device);
        check(scope)?;
        let scope=device.push_error_scope(ErrorFilter::Validation);
        let frame=buffer(&device,"frame",&[0f32;128],BufferUsages::UNIFORM|BufferUsages::COPY_DST);
        let shadow=depth(&device,SHADOW*2,SHADOW);
        let noise=sampled(&device,&queue,"noise",256,4,&[&shaders::noise_bytes()],false,1);
        let repeat=sampler(&device,AddressMode::Repeat,None);
        let clamp=sampler(&device,AddressMode::ClampToEdge,None);
        let compare=sampler(&device,AddressMode::ClampToEdge,Some(CompareFunction::LessEqual));
        let sky=bind(&device,&passes.sky,&[(0,frame.as_entire_binding()),(1,image(&noise)),(2,filter(&repeat))]);
        let sun=bind(&device,&passes.shadow,&[(0,frame.as_entire_binding())]);
        check(scope)?;
        let timing=timestamp_supported.then(||{
            let queries=device.create_query_set(&QuerySetDescriptor{label:Some("GPU frame timestamps"),ty:QueryType::Timestamp,count:2});
            let resolve=device.create_buffer(&BufferDescriptor{label:Some("GPU timestamp resolve"),size:16,usage:BufferUsages::QUERY_RESOLVE|BufferUsages::COPY_SRC,mapped_at_creation:false});
            let readback=device.create_buffer(&BufferDescriptor{label:Some("GPU timestamp readback"),size:16,usage:BufferUsages::MAP_READ|BufferUsages::COPY_DST,mapped_at_creation:false});
            Timing{queries,resolve,readback,period_ns:queue.get_timestamp_period(),enabled:false}
        });
        Ok(Self{desc,software,device,queue,passes,frame,noise,shadow,repeat,clamp,compare,sky,sun,chapter:None,targets:None,timing,last_gpu_ms:None})
    }
    pub fn timestamp_supported(&self)->bool{self.timing.is_some()}
    pub fn enable_timing(&mut self,enabled:bool){if let Some(t)=self.timing.as_mut(){t.enabled=enabled;}}
    pub fn last_gpu_ms(&self)->Option<f64>{self.last_gpu_ms}
    pub fn upload(&mut self,world:&Geo,assets:&Assets,chars:&[char])->R<()> {
        let d=&self.device;
        let atlas=font::atlas(chars)?;
        let scope=d.push_error_scope(ErrorFilter::Validation);
        let model=Batch::new(d,world);
        let layers=assets.textures.iter().map(Vec::as_slice).collect::<Vec<_>>();
        let surfaces=sampled(d,&self.queue,"base colors",TEX as u32,4,&layers,true,10);
        let glyphs=sampled(d,&self.queue,"HUD atlas",2048,1,&[&atlas],false,5);
        let world=bind(d,&self.passes.world,&[
            (0,self.frame.as_entire_binding()),(1,image(&self.noise)),(2,filter(&self.repeat)),
            (3,image(&self.shadow)),(4,filter(&self.compare)),(5,image(&surfaces)),
        ]);
        let ui=bind(d,&self.passes.ui,&[(7,filter(&self.clamp)),(9,image(&glyphs))]);
        check(scope)?;
        self.chapter=Some(Chapter{model,world,ui});
        Ok(())
    }
    pub fn render(&mut self,frame:&[f32;128],actors:&Geo,hud:&[UiVertex],width:i32,height:i32)->R<()>{
        if !(64..=4096).contains(&width)||!(64..=4096).contains(&height){return Err("渲染尺寸超限".into())}
        let (w,h)=(width as u32,height as u32);
        let chapter=self.chapter.as_ref().ok_or("需要先上传场景")?;
        let d=&self.device;
        let scope=d.push_error_scope(ErrorFilter::Validation);
        if self.targets.as_ref().is_none_or(|t|t.w!=w||t.h!=h){
            self.targets=Some(Targets::new(self,w,h));
        }
        let target=self.targets.as_ref().unwrap();
        self.queue.write_buffer(&self.frame,0,bytes(frame));
        let dynamic=Batch::new(d,actors);
        let p=&self.passes;
        let geo=|pass:&mut RenderPass<'_>,tile|{
            if let Some(model)=&chapter.model{model.draw(pass,tile)}
            if let Some(model)=&dynamic{model.draw(pass,tile)}
        };
        let mut commands=d.create_command_encoder(&CommandEncoderDescriptor{label:Some("Voyager capture")});
        let timed=self.timing.as_ref().is_some_and(|t|t.enabled);
        self.last_gpu_ms=None;
        {
            let mut pass=commands.begin_render_pass(&RenderPassDescriptor{
                label:Some("directional shadows"),color_attachments:&[],
                depth_stencil_attachment:depth_attachment(&self.shadow),
                timestamp_writes:timed.then(||RenderPassTimestampWrites{query_set:&self.timing.as_ref().unwrap().queries,beginning_of_pass_write_index:Some(0),end_of_pass_write_index:None}),
                ..Default::default()
            });
            pass.set_pipeline(&p.shadow);pass.set_bind_group(0,&self.sun,&[]);
            for tile in 0..2 {
                pass.set_viewport((tile*SHADOW) as f32,0.,SHADOW as f32,SHADOW as f32,0.,1.);
                geo(&mut pass,tile);
            }
        }
        {
            let mut pass=commands.begin_render_pass(&RenderPassDescriptor{
                label:Some("sky and world"),color_attachments:&[color_attachment(&target.levels[0])],
                depth_stencil_attachment:depth_attachment(&target.depth),..Default::default()
            });
            screen(&mut pass,&p.sky,&self.sky);
            pass.set_pipeline(&p.world);pass.set_bind_group(0,&chapter.world,&[]);geo(&mut pass,0);
        }
        for (i,group) in target.down.iter().enumerate(){
            let mut pass=commands.begin_render_pass(&RenderPassDescriptor{
                label:Some("bloom mip"),color_attachments:&[color_attachment(&target.levels[i+1])],..Default::default()
            });
            screen(&mut pass,&p.down,group);
        }
        {
            let output=view(&target.output);
            let mut pass=commands.begin_render_pass(&RenderPassDescriptor{
                label:Some("tone mapping and HUD"),color_attachments:&[color_attachment(&output)],
                timestamp_writes:timed.then(||RenderPassTimestampWrites{query_set:&self.timing.as_ref().unwrap().queries,beginning_of_pass_write_index:None,end_of_pass_write_index:Some(1)}),
                ..Default::default()
            });
            screen(&mut pass,&p.post,&target.post);
            if !hud.is_empty(){
                let data=buffer(d,"HUD",hud,BufferUsages::VERTEX);
                pass.set_pipeline(&p.ui);pass.set_bind_group(0,&chapter.ui,&[]);
                pass.set_vertex_buffer(0,data.slice(..));pass.draw(0..hud.len() as u32,0..1);
            }
        }
        commands.copy_texture_to_buffer(target.output.as_image_copy(),TexelCopyBufferInfo{
            buffer:&target.copy,layout:TexelCopyBufferLayout{offset:0,bytes_per_row:Some(target.pitch),rows_per_image:None}
        },extent(w,h));
        if timed {
            let t=&self.timing.as_ref().unwrap();
            commands.resolve_query_set(&t.queries,0..2,&t.resolve,0);
            commands.copy_buffer_to_buffer(&t.resolve,0,&t.readback,0,16);
        }
        check(scope)?;
        let scope=d.push_error_scope(ErrorFilter::Validation);
        self.queue.submit([commands.finish()]);
        check(scope)?;
        if timed { self.read_timing()?; }
        Ok(())
    }
    fn read_timing(&mut self)->R<()>{
        let Some(t)=self.timing.as_ref()else{return Ok(())};
        let slice=t.readback.slice(..);
        let (tx,rx)=mpsc::sync_channel(1);
        slice.map_async(MapMode::Read,move|status|{let _=tx.send(status);});
        self.device.poll(PollType::Wait{submission_index:None,timeout:Some(Duration::from_secs(30))})
            .map_err(|e|format!("等待 GPU 时间戳失败 · {e}"))?;
        rx.recv_timeout(Duration::from_secs(2)).map_err(|_|"GPU 时间戳回调超时".to_owned())?
            .map_err(|e|format!("GPU 时间戳映射失败 · {e}"))?;
        let bytes=slice.get_mapped_range().map_err(|e|format!("读取 GPU 时间戳失败 · {e}"))?;
        let start=u64::from_le_bytes(bytes[0..8].try_into().unwrap());
        let end=u64::from_le_bytes(bytes[8..16].try_into().unwrap());
        drop(bytes);t.readback.unmap();
        if end>=start { self.last_gpu_ms=Some((end-start)as f64*t.period_ns as f64/1_000_000.); }
        Ok(())
    }
    pub fn pixels(&self)->R<Vec<u8>>{
        let target=self.targets.as_ref().ok_or("尚未绘制")?;
        let slice=target.copy.slice(..);
        let (tx,rx)=mpsc::sync_channel(1);
        slice.map_async(MapMode::Read,move|status|{let _=tx.send(status);});
        let wait=PollType::Wait{submission_index:None,timeout:Some(Duration::from_secs(120))};
        if let Err(e)=self.device.poll(wait){
            target.copy.unmap();
            return Err(format!("等待画面读回失败 · {e}"))
        }
        rx.recv_timeout(Duration::from_secs(2)).map_err(|_|"等待读回回调超时")?
            .map_err(|e|format!("缓冲区映射失败 · {e}"))?;
        let rgba=slice.get_mapped_range()
            .map(|mapped|strip_padding(&mapped,target.pitch as usize,target.w as usize))
            .map_err(|e|format!("读取映射数据失败 · {e}"));
        target.copy.unmap();
        rgba
    }
}
fn strip_padding(rows:&[u8],pitch:usize,width:usize)->Vec<u8>{
    let mut pixels=Vec::with_capacity(rows.len()/pitch*width*4);
    // Vulkan maps the top row first. The shared PNG writer consumes bottom-up rows.
    for row in rows.chunks_exact(pitch).rev(){pixels.extend_from_slice(&row[..width*4]);}
    pixels
}

#[cfg(test)]mod tests{
    use super::*;
    #[test]fn readback_removes_padding_and_flips_exactly_once(){
        let mut rows=vec![77;512];rows[..4].copy_from_slice(&[1,2,3,4]);
        rows[256..260].copy_from_slice(&[5,6,7,8]);
        assert_eq!(strip_padding(&rows,256,1),[5,6,7,8,1,2,3,4]);
    }
}
