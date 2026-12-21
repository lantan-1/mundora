//! Local opt-in recording checkpoints. Every distinct simulation tick is
//! a fixed-size record. A partial record can be drawn again independently.
//! Encoding, input simulation and audio always start over on a fresh stage.
use super::*;
use crate::engine::{archive::crc32,capture::Image};
use std::io::{ErrorKind,Seek,SeekFrom};

const FRAME_HEADER:u64=12;
pub(super) struct Checkpoint {
    file:fs::File, path:PathBuf, start:u64, width:usize, height:usize, stride:u64,
}

fn problem(reason:&str)->String {
    diagnostic("E_RECORD_CACHE",0,reason,"保持原游戏包、编译器、设备和录制参数，或使用新的输出目录。不会删除不匹配的断点")
}

impl Checkpoint {
    pub(super) fn open(target:&Path,book:&Book,level:usize,cfg:&Settings,device:&str)->Result<Self>{
        let path=target.with_file_name(format!(".{}.sfrec",target.file_name().ok_or_else(||invalid("缺少输出目录"))?.to_string_lossy()));
        let exe=fs::read(env::current_exe().map_err(io)?).map_err(io)?;
        // The compiler contains the renderer and HUD. Never splice output
        // from a different build, game, chapter, device or sampling clock.
        let header=format!("SFREC1 {:08x} {:08x} {:08x} {level} {} {} {} {} {} {} {} {} {}\n",
            crc32(&exe),book.content_id,book.fingerprint,cfg.first,cfg.last,cfg.hold,
            cfg.fps,cfg.width,cfg.height,cfg.clean,cfg.mp4,quote(device));
        Self::open_file(path,header.as_bytes(),cfg.width,cfg.height)
    }
    fn open_file(path:PathBuf,header:&[u8],width:usize,height:usize)->Result<Self>{
        let mut opts=fs::OpenOptions::new();
        opts.read(true).write(true);
        let (mut file,new)=match opts.create_new(true).open(&path){
            Ok(f)=>(f,true),
            Err(e) if e.kind()==ErrorKind::AlreadyExists=>{
                let meta=fs::symlink_metadata(&path).map_err(io)?;
                if !meta.is_file(){return Err(problem("断点路径不是普通文件"))}
                #[cfg(unix)] {
                    use std::os::unix::fs::MetadataExt;
                    if meta.nlink()!=1{return Err(problem("断点路径存在其他硬链接"))}
                }
                (opts.create_new(false).open(&path).map_err(io)?,false)
            }
            Err(e)=>return Err(io(e)),
        };
        file.try_lock().map_err(|_|problem("录制断点正被使用或文件系统不支持锁"))?;
        if new{
            file.write_all(header).map_err(io)?;
            file.sync_data().map_err(io)?;
        }else{
            let mut existing=vec![0u8;header.len()];
            if file.read_exact(&mut existing).is_err() || existing!=header{
                return Err(problem("录制断点的参数或版本不匹配"))
            }
        }
        Ok(Self{file,path,start:header.len() as u64,width,height,stride:FRAME_HEADER+(width*height*4)as u64})
    }
    fn seek(&mut self,index:usize)->Result<()>{
        self.file.seek(SeekFrom::Start(self.start+self.stride*index as u64)).map_err(io)?;
        Ok(())
    }
    pub(super) fn read(&mut self,index:usize,tick:usize,digest:u32)->Result<Option<Image>>{
        self.seek(index)?;
        let mut header=[0u8;FRAME_HEADER as usize];
        let exact=|f:&mut fs::File,buf:&mut [u8]|match f.read_exact(buf){
            Ok(())=>Ok(true),Err(e) if e.kind()==ErrorKind::UnexpectedEof=>Ok(false),Err(e)=>Err(io(e)),
        };
        if !exact(&mut self.file,&mut header)? || header[..4]!=(tick as u32).to_le_bytes()
            || header[4..8]!=digest.to_le_bytes(){return Ok(None)}
        let mut data=vec![0u8;self.width*self.height*4];
        if !exact(&mut self.file,&mut data)? || header[8..]!=crc32(&data).to_le_bytes(){return Ok(None)}
        Ok(Image::from_rgba(self.width,self.height,data).ok())
    }
    pub(super) fn store(&mut self,index:usize,tick:usize,digest:u32,image:&Image)->Result<()>{
        self.seek(index)?;
        for value in [tick as u32,digest,crc32(&image.pixels)] {
            self.file.write_all(&value.to_le_bytes()).map_err(io)?;
        }
        self.file.write_all(&image.pixels).map_err(io)?;
        self.file.sync_data().map_err(io)
    }
    // Only drop a recognized, exclusively held checkpoint after publication.
    // A cleanup failure cannot undo the successful creation of the final movie.
    pub(super) fn finish(self){
        drop(self.file);
        if let Err(e)=fs::remove_file(&self.path){
            eprintln!("record: could not remove {} ({e})",self.path.display());
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn example()->Image{
        let data=[0,55,116,214].into_iter().flat_map(|v|[v,v,v,255]).collect();
        Image::from_rgba(2,2,data).unwrap()
    }
    #[test]
    fn cache_checks_identity_locks_pixels_and_partial_tail(){
        let path=env::temp_dir().join(format!("specforge-{}-{:?}.sfrec",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let open=|header:&[u8]|Checkpoint::open_file(path.clone(),header,2,2);
        let mut cache=open(b"SFREC1 A\n").unwrap();
        assert!(open(b"SFREC1 A\n").is_err());
        assert!(cache.read(0,1,2).unwrap().is_none());
        let image=example();
        for i in 0..3{cache.store(i,i+1,2,&image).unwrap();}
        let n=cache.file.metadata().unwrap().len();
        cache.file.set_len(n-1).unwrap();
        cache.seek(1).unwrap();
        cache.file.seek(SeekFrom::Current(FRAME_HEADER as i64)).unwrap();
        cache.file.write_all(&[33]).unwrap();
        drop(cache);
        assert!(open(b"SFREC1 B\n").is_err());
        let mut cache=open(b"SFREC1 A\n").unwrap();
        assert_eq!(cache.read(0,1,2).unwrap().unwrap().pixels,image.pixels);
        assert!(cache.read(0,8,2).unwrap().is_none());
        assert!(cache.read(0,1,7).unwrap().is_none());
        for i in 1..3{
            assert!(cache.read(i,i+1,2).unwrap().is_none());
            cache.store(i,i+1,2,&image).unwrap();
            assert_eq!(cache.read(i,i+1,2).unwrap().unwrap().pixels,image.pixels);
        }
        cache.finish();
        assert!(!path.exists());
    }
}
