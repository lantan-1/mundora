#[derive(Default, Debug, Clone)]
pub struct Mesh {
	pub points: Vec<[f32; 3]>,
	pub index: Vec<u32>,
	pub triangles: Vec<[u32; 3]>,
	pub normals: Vec<[f32; 3]>,
	pub uv: Vec<[f32; 2]>,
    /// Optional material slot per vertex instance. An empty table denotes slot zero.
    pub slots:Vec<u16>,
}
impl Mesh {
    pub fn slots_count(&self)->usize{self.slots.iter().copied().max().unwrap_or(0)as usize+1}
    pub fn assign_groups(&mut self,groups:&[u32])->Result<(),&'static str>{
        if groups.is_empty(){self.slots.clear();return Ok(())}
        self.check()?;
        if groups.len()!=self.triangles.len()||groups.iter().any(|&v|v>=256){return Err("无效的三角形材质组")}
        if groups.iter().all(|&v|v==0){self.slots.clear();return Ok(())}
        self.slots=vec![u16::MAX;self.index.len()];
        let mut splits=std::collections::BTreeMap::new();
        for (t,&group)in self.triangles.iter_mut().zip(groups){
            let group=group as u16;
            for index in t{
                let i=*index as usize;let slot=self.slots[i];
                if slot==u16::MAX||slot==group{self.slots[i]=group;continue}
                if self.index.len()>=1_200_000{return Err("按材质拆分后的顶点实例过多")}
                *index=*splits.entry((i,group)).or_insert_with(||{
                    let next=self.index.len()as u32;
                    self.index.push(self.index[i]);self.normals.push(self.normals[i]);self.uv.push(self.uv[i]);self.slots.push(group);next
                });
            }
        }
        for v in &mut self.slots{if *v==u16::MAX{*v=0}}
        Ok(())
    }
    pub fn used_slots(&self)->Vec<u16>{
        if self.slots.is_empty(){return vec![0]}
        let mut ids=[false;256];
        for tri in &self.triangles{ids[self.slots[tri[0]as usize]as usize]=true;}
        ids.iter().enumerate().filter_map(|(i,&v)|v.then_some(i as u16)).collect()
    }
	pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
		let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
		for p in &self.points {
			for k in 0..3 {
				lo[k] = lo[k].min(p[k]);
				hi[k] = hi[k].max(p[k]);
			}
		}
		(lo, hi)
	}
	pub fn check(&self) -> Result<(), &'static str> {
		if self.points.len() < 3 || self.index.len() < 3 || self.triangles.is_empty() {
			return Err("空网格");
		}
		if self.index.iter().any(|&v| v as usize >= self.points.len())
			|| self.triangles.iter().flatten().any(|&v| v as usize >= self.index.len())
		{
			return Err("网格索引越界");
		}
		if self
			.points
			.iter()
			.flatten()
			.chain(self.normals.iter().flatten())
			.chain(self.uv.iter().flatten())
			.any(|x| !x.is_finite() || x.abs() > 1.0e8)
		{
			return Err("顶点或属性含无效数值");
		}
        if !self.slots.is_empty()&&(self.slots.len()!=self.index.len()||self.slots.iter().any(|&v|v>255)){
            return Err("材质槽数量或索引无效")
        }
        if !self.slots.is_empty()&&self.triangles.iter().any(|t|{
            let [a,b,c]=t.map(|i|self.slots[i as usize]);a!=b||b!=c
        }){return Err("单个三角形跨越了不同材质槽")}
		if self.normals.len() != self.index.len() || self.uv.len() != self.index.len() {
			return Err("缺少按顶点实例存储的法线或首层 UV");
		}
		Ok(())
	}
}
