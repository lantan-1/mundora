//! Opt-in swap-to-swap wall time, including sync, input and the frame limiter.
//! No GPU synchronization or readback is introduced in the window loop.
use std::{fs::File,io::{self,BufWriter,Write},path::Path,time::{Duration,Instant}};

pub struct Meter {
    out: BufWriter<File>,
    source: String,
    previous: Option<(Instant,(usize,usize))>,
    elapsed: Duration,
    samples: u32,
    frame: u64,
}
impl Meter {
    pub fn open(path:&Path,id:u32,device:&str)->io::Result<Self>{
        let mut out=BufWriter::new(File::create_new(path)?);
        writeln!(out,"frame,swap_interval_ms,width,height,static_triangles,dynamic_triangles,tick,content_id,renderer")?;
        let source=format!("{id:08x},\"{}\"",device.replace('"',"\"\""));
        Ok(Self{out,source,previous:None,elapsed:Duration::ZERO,samples:0,frame:0})
    }
    pub fn reset(&mut self){
        self.previous=None;
        self.elapsed=Duration::ZERO;
        self.samples=0;
    }
    pub fn swap(&mut self,now:Instant,size:(usize,usize),world:usize,actors:usize,tick:u32)->io::Result<Option<String>>{
        if self.previous.is_some_and(|(_,old)|old!=size){self.reset()}
        let Some((last,_))=self.previous.replace((now,size)) else{return Ok(None)};
        let dt=now-last;
        self.frame+=1;
        writeln!(self.out,"{},{:.6},{},{},{world},{actors},{tick},{}",self.frame,dt.as_secs_f64()*1000.,size.0,size.1,self.source)?;
        self.elapsed+=dt;
        self.samples+=1;
        if self.elapsed<Duration::from_millis(500){return Ok(None)}
        self.out.flush()?;
        let ms=self.elapsed.as_secs_f64()*1000./f64::from(self.samples);
        self.elapsed=Duration::ZERO;
        self.samples=0;
        Ok(Some(format!("{:.1} FPS  {ms:.2} ms",1000./ms)))
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn swap_intervals_exclude_focus_and_resize_gaps(){
        let path=std::env::temp_dir().join(format!("voyager-meter-{}.csv",std::process::id()));
        let mut m=Meter::open(&path,42,"test,renderer").unwrap();
        assert!(Meter::open(&path,42,"test").is_err());
        let start=Instant::now();
        let swap=|m:&mut Meter,ms,w|m.swap(start+Duration::from_millis(ms),(w,720),1000000,20,0).unwrap();
        assert!(swap(&mut m,0,1280).is_none());
        assert_eq!(swap(&mut m,500,1280).unwrap(),"2.0 FPS  500.00 ms");
        m.reset();
        assert!(swap(&mut m,3000,1280).is_none());
        assert!(swap(&mut m,5000,1440).is_none());
        swap(&mut m,5010,1440);
        drop(m);
        let text=std::fs::read_to_string(&path).unwrap();
        assert_eq!(text.lines().count(),3);
        assert!(text.contains("2,10.000000,1440,720,1000000,20,0,0000002a,"));
        std::fs::remove_file(path).unwrap();
    }
}
