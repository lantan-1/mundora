//! Explicit reuse of editor-derived assets from a user-selected, local SFP.
//! This is an alternative source, never an implicit fallback for missing files.
use crate::{diagnostic, engine::{archive::Project,rig::Skin},forge,geometry::Mesh,Result};
use std::collections::BTreeMap;

pub struct Reuse {
    pub content_id:u32,
    project:Project,
    meshes:BTreeMap<String,usize>,
    textures:BTreeMap<String,usize>,
}

fn editor_path(path:&str)->bool {
    (path.starts_with("ue/")||path.starts_with("project/"))&&path.to_ascii_lowercase().ends_with(".uasset")
}

impl Reuse {
    pub fn open(name:&str) -> Result<Self> {
        let fail=|m:&str|diagnostic("E_REUSE",0,m,"--reuse 需要只含一章且资源路径明确的本地 .sfp 文件");
        let book=forge::book_file(name)?;
        if book.len()!=1{return Err(fail("复用来源必须为单章"))}
        let project=book.project(0).map_err(fail)?;
        let mut meshes=BTreeMap::new();
        let mut textures=BTreeMap::new();
        for (assets,index) in [(&project.scene.assets,&mut meshes),(&project.scene.textures,&mut textures)]{
            for (id,a) in assets.iter().enumerate(){
                if !editor_path(&a.path){continue}
                if index.insert(a.path.clone(),id).is_some(){return Err(fail("来源包含相同路径的多份资产，不能唯一定位"))}
            }
        }
        if meshes.is_empty()&&textures.is_empty(){return Err(fail("来源没有 ue/ 或 project/ 路径的 UE 资产"))}
        Ok(Self{content_id:book.content_id,project,meshes,textures})
    }
    pub fn mesh(&self,path:&str)->Option<(&Mesh,Option<&Skin>)>{
        let i=*self.meshes.get(path)?;
        Some((&self.project.assets.meshes[i],self.project.assets.skins.get(&i)))
    }
    pub fn texture(&self,path:&str)->Option<&[u8]>{
        self.project.assets.textures.get(*self.textures.get(path)?).map(Vec::as_slice)
    }
}

#[cfg(test)]mod tests{
    use super::*;
    #[test]fn only_content_root_assets_are_eligible(){
        for name in ["ue/Block.uasset","project/Water.UASSET"]{assert!(editor_path(name))}
        for name in ["ue/Block.obj","file.uasset","assets/bird.glb"]{assert!(!editor_path(name))}
    }
}
