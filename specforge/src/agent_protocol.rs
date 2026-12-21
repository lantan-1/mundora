//! Bounded JSON Lines and compact console syntax share a single command model.
use crate::{engine::sim::*,json::{self,Value},quote,Result};
use super::{angle,fail,keys,num};

#[derive(Debug)]
pub enum Action {
    Help, State, Inspect, Events(usize), Reset, Retry, Quit,
    Replay(usize), Chapter(usize),
    Step{frames:usize,input:Input,repeat_delta:bool},
    Path(String), Go(String,usize), Run(usize),
    Visibility{target:String,w:usize,h:usize},
    Snapshot{path:String,w:usize,h:usize,clean:bool},
}

fn count(s:&str,max:usize)->Result<usize>{
    let n=num(s,max)?;
    if n==0{return Err(fail("帧数必须大于零"))}
    Ok(n)
}
fn text(line:&str)->Result<Action>{
    use Action::*;
    let words=line.split_whitespace().collect::<Vec<_>>();
    Ok(match words.as_slice(){
        ["help"]=>Help,["state"]=>State,["inspect"]=>Inspect,["quit"]=>Quit,
        ["reset"]=>Reset,["retry"]=>Retry,["events"]=>Events(0),
        ["events",i]=>Events(num(i,8192)?),
        ["chapter",i]=>Chapter(count(i,24)?),
        ["replay",n]=>Replay(num(n,36000)?),
        ["run"]=>Run(36000),["run",n]=>Run(count(n,36000)?),
        ["path",s]=>Path(s.to_string()),
        ["visibility",id]=>Visibility{target:id.to_string(),w:1600,h:900},
        ["visibility",id,w,h]=>{
            let w=w.parse::<usize>().ok().filter(|w|(320..=4096).contains(w)).ok_or_else(||fail("宽度应为 320..4096"))?;
            let h=h.parse::<usize>().ok().filter(|h|(180..=4096).contains(h)).ok_or_else(||fail("高度应为 180..4096"))?;
            Visibility{target:id.to_string(),w,h}
        }
        ["goto",s]=>Go(s.to_string(),1800),
        ["goto",s,n]=>Go(s.to_string(),count(n,3600)?),
        ["wait",n]=>Step{frames:count(n,3600)?,input:Input::default(),repeat_delta:false},
        ["step",n,k]|["step",n,k,_,_]=>{
            let mut input=Input::new(keys(k)?);
            if words.len()==5 {input.dx=angle(words[3])?;input.dy=angle(words[4])?;}
            Step{frames:count(n,3600)?,input,repeat_delta:false}
        }
        ["snapshot",s]=>Snapshot{path:s.to_string(),w:1280,h:720,clean:false},
        _=>return Err(fail("动作名称或参数数量无效")),
    })
}

pub fn parse(line:&str,id:&mut Option<String>)->Result<(Action,bool)>{
    use Action::*;
    let line=line.trim();
    if !line.starts_with('{'){return text(line).map(|c|(c,false))}
    let root=json::parse(line.as_bytes()).map_err(fail)?;
    let obj=root.object().map_err(fail)?;
    if let Some(value)=obj.get("id"){
        *id=Some(match value{
            Value::String(s) if s.len()<=128=>quote(s),
            Value::Number(_)=>value.size().map_err(|_|fail("数字 id 必须是 u32"))?.to_string(),
            _=>return Err(fail("id 需为不超过 128 字节的字符串或 u32")),
        });
    }
    let string=|key:&str|->Result<&str>{
        obj.get(key).and_then(|v|v.text().ok()).filter(|s|!s.trim().is_empty()&&!s.chars().any(char::is_control))
            .ok_or_else(||fail(&format!("{key} 需要非空文本")))
    };
    let flag=|key:&str|->Result<bool>{
        match obj.get(key){None=>Ok(false),Some(Value::Bool(b))=>Ok(*b),_=>Err(fail(&format!("{key} 需要布尔值")))}
    };
    let number=|key:&str,min:usize,max:usize,default:Option<usize>|->Result<usize>{
        let n=match obj.get(key){Some(x)=>x.size().ok(),None=>default};
        n.filter(|v|(min..=max).contains(v)).ok_or_else(||fail(&format!("{key} 应为 {min} 到 {max} 的整数")))
    };
    let delta=|key:&str|->Result<i16>{
        let Some(v)=obj.get(key) else{return Ok(0)};
        match v{
            Value::Number(n) if n.fract()==0.0&&(*n>=-32768.0&&*n<=32767.0)=>Ok(*n as i16),
            _=>Err(fail("输入增量 dx 和 dy 需要 i16 整数")),
        }
    };
    let rotation=|key:&str|->Result<i16>{
        match obj.get(key){
            Some(v)=>angle(&v.f().map_err(fail)?.to_string()),None=>Ok(0),
        }
    };
    let command=string("cmd")?;
    let allowed:&[&str]=match command {
        "help"|"state"|"inspect"|"reset"|"retry"|"quit"=>&[],
        "events"=>&["from"],"chapter"=>&["chapter"],"replay"=>&["tick"],
        "path"=>&["target"],"goto"=>&["target","max_frames","dry_run"],
        "run"=>&["max_frames","dry_run"],"wait"=>&["frames","dry_run"],
        "step"=>&["frames","keys","yaw","pitch","dry_run"],
        "input"=>&["frames","buttons","dx","dy","dry_run"],
        "visibility"=>&["target","width","height"],
        "snapshot"=>&["path","width","height","clean"],
        _=>return Err(fail("未知的 cmd")),
    };
    for field in obj.keys(){
        if field!="id"&&field!="cmd"&&!allowed.contains(&field.as_str()){
            return Err(fail(&format!("{command} 不接受字段 {field}")))
        }
    }
    let action=match command{
        "help"=>Help,"state"=>State,"inspect"=>Inspect,"reset"=>Reset,"retry"=>Retry,"quit"=>Quit,
        "events"=>Events(number("from",0,8192,Some(0))?),
        "chapter"=>Chapter(number("chapter",1,24,None)?),
        "replay"=>Replay(number("tick",0,36000,None)?),
        "path"=>Path(string("target")?.into()),
        "visibility"=>Visibility{target:string("target")?.into(),
            w:number("width",320,4096,Some(1600))?,h:number("height",180,4096,Some(900))?},
        "goto"=>Go(string("target")?.into(),number("max_frames",1,3600,Some(1800))?),
        "run"=>Run(number("max_frames",1,36000,Some(36000))?),
        "wait"=>Step{frames:number("frames",1,3600,None)?,input:Input::default(),repeat_delta:false},
        "input"=>Step{
            frames:number("frames",1,36000,None)?,
            input:Input{bits:number("buttons",0,KEYS as usize,None)? as u32,dx:delta("dx")?,dy:delta("dy")?},
            repeat_delta:true,
        },
        "step"=>{
            let bits=match obj.get("keys"){
                Some(Value::Array(items))=>{
                    let mut bits=0;for item in items{bits|=keys(item.text().map_err(fail)?)?;}bits
                }
                Some(v)=>keys(v.text().map_err(fail)?)?,
                None=>0,
            };
            Step{frames:number("frames",1,3600,Some(1))?,
                 input:Input{bits,dx:rotation("yaw")?,dy:rotation("pitch")?},repeat_delta:false}
        }
        "snapshot"=>Snapshot{path:string("path")?.into(),clean:flag("clean")?,
            w:number("width",320,4096,Some(1280))?,h:number("height",180,4096,Some(720))?},
        _=>unreachable!(),
    };
    Ok((action,flag("dry_run")?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]fn compact_and_json_have_the_same_input(){
        for cmd in [r#"{"cmd":"step","keys":["W","shift"],"frames":18,"yaw":15}"#,"step 18 w+shift 15 0"]{
            let (Action::Step{frames,input,repeat_delta},false)=parse(cmd,&mut None).unwrap()else{panic!()};
            assert_eq!(frames,18);assert_eq!(input.bits,UP|SPRINT);
            assert_eq!(input.dx,angle("15").unwrap());assert!(!repeat_delta);
        }
    }
    #[test]fn invalid_fields_never_fall_back_to_live_commands(){
        for cmd in [r#"{"cmd":"step","dryrun":true}"#,r#"{"cmd":"wait","frames":0}"#,
            r#"{"cmd":"step","keys":["admin"]}"#,r#"{"cmd":"snapshot","path":"a.png","width":1}"#,
            r#"{"cmd":"input","buttons":32768,"frames":1}"#,r#"{"cmd":"input","buttons":1,"dx":1.2,"frames":1}"#,
            r#"{"cmd":"quit","dry_run":true}"#,r#"{"cmd":"help","cmd":"wait"}"#,"step 3 W NaN 0"]{
            assert!(parse(cmd,&mut None).is_err(),"{cmd}");
        }
    }
}
