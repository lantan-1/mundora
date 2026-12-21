// Offline local acceptance tool. Reuse the licensed M64 rig and room only.
// rustc --edition 2021 tools/depot/depot.rs; depot game.sfp art output.sfp
#![allow(dead_code)]
#[path="../../src/geometry.rs"] mod geometry;
#[path="../../src/engine/mod.rs"] mod engine;
use engine::{archive::{self,Assets},book::Book,geo::{Geo,Vertex},math::*,pilot,spec::{Material,Scene}};
use geometry::Mesh;
use std::{f32::consts::TAU,fs,path::Path};

// The mesh stores the slot number, not a baked vertex colour.
fn m(slot:u32)->Material{Material::flat(slot)}
fn block(g:&mut Geo,slot:u32,x:f32,y:f32,z:f32,w:f32,d:f32,h:f32){
    g.block(v(x,y,z),v(w,d,h),0.,m(slot))
}
fn rod(g:&mut Geo,a:V,b:V,r:f32,slot:u32){g.pole(a,b,r,r,8,m(slot))}
fn graphic(g:&mut Geo,p:V,u:V,h:V,region:usize){
    let [l,t,r,b]=[[2.,2.,509.,122.],[3.,131.,246.,380.],[257.,131.,508.,380.],[3.,390.,508.,508.]][region];
    let n=u.cross(h).norm();
    g.quad([(p-u-h,l,b),(p+u-h,r,b),(p+u+h,r,t),(p-u+h,l,t)]
        .map(|(p,x,y)|Vertex::new(p,n,[x/512.,y/512.],m(10))));
}
fn pad(g:&mut Geo){
    let xs=[-12.,-8.,-4.5,-1.44,1.66,4.76,8.3,12.];
    let ys=[-12.,-8.,-3.45,0.50,4.45,8.4,12.];
    for (j,y) in ys.windows(2).enumerate(){for (i,x) in xs.windows(2).enumerate(){
        let slot=if (3..=4).contains(&i)&&(2..=4).contains(&j){1}else{0};
        block(g,slot,(x[0]+x[1])*0.5,(y[0]+y[1])*0.5,-0.06,x[1]-x[0],y[1]-y[0],0.12);
    }}
    // Inlaid parking lines, broken approach stripe and drainage grates.
    for x in [-1.4,4.72]{
        block(g,6,x,0.2,0.005,0.105,6.3,0.01);
        for s in [-1.,1.]{
            block(g,6,x+(1.6-x).signum()*0.42,0.2+s*3.12,0.005,0.93,0.1,0.01);
        }
    }
    for i in -5..6{
        block(g,7,-4.2,1.74*i as f32,0.005,0.1,0.87,0.01);
    }
    for y in [-3.44,4.45]{
        block(g,4,1.68,y,0.003,6.36,0.21,0.008);
        for i in 0..72{block(g,14,-1.43+i as f32*0.088,y,0.01,0.035,0.2,0.009)}
    }
    for i in 0..11{
        let x=5.15+i as f32*0.35;
        g.block(v(x,2.92,0.007),v(0.15,0.95,0.012),0.58,m(6));
    }
    for x in [-0.68,3.98] {
        for i in 0..4 {
            block(g,7,x,-4.2-i as f32*1.45,0.005,0.08,0.96,0.009);
        }
    }
    for y in [-5.3,-7.8]{
        for s in [-1.,1.]{
            g.block(v(-4.2+s*0.31,y,0.013),v(0.78,0.14,0.012),s*0.57,m(6));
        }
    }
}
fn glazing(g:&mut Geo,x:f32,y:f32,z:f32,w:f32,h:f32,n:i32){
    block(g,4,x,y,z,w+0.16,0.15,h+0.16);
    for i in 0..n{
        let u=x-w*0.5+(i as f32+0.5)*w/n as f32;
        for s in [-1.,1.]{
            block(g,8,u,y-0.075,z+s*h*0.25,w/n as f32-0.048,0.055,h*0.5-0.045);
        }
    }
    block(g,18,x,y-0.1,z-h*0.5-0.075,w+0.32,0.28,0.06);
}
fn shed(g:&mut Geo){
    // Open central service bay with a rear work wall, high windows and gantry.
    block(g,2,2.47,9.66,2.45,12.48,0.24,4.9);
    for (x,w) in [(-1.94,3.64),(6.73,4.0)]{
        block(g,2,x,7.6,2.35,w,4.4,4.7);
        block(g,1,x,5.35,0.3,w,0.18,0.6);
        block(g,5,x,5.305,0.69,w,0.12,0.15);
        block(g,3,x,5.34,3.91,w,0.15,1.3);
    }
    block(g,2,2.48,5.37,4.23,12.55,0.22,1.42);
    block(g,4,2.48,5.16,3.58,12.9,0.34,0.21);
    block(g,4,2.48,7.55,4.96,13.08,5.15,0.2);
    block(g,5,2.48,5.0,4.96,13.12,0.16,0.22);
    for x in [-3.78,-0.12,4.74,8.78]{
        block(g,4,x,5.25,2.4,0.22,0.27,4.8);
        block(g,5,x,5.10,2.38,0.13,0.08,4.76);
        block(g,4,x,5.18,0.38,0.34,0.46,0.76);
        for i in 0..3{
            g.block(v(x,4.93,0.16+0.22*i as f32),v(0.3,0.025,0.108),0.,m(6));
        }
    }
    for x in [0.08,4.56]{
        block(g,4,x,7.45,3.5,0.14,4.22,0.22);
        block(g,9,x,7.41,3.385,0.08,3.72,0.035);
        for y in [5.5,7.5,9.35] {block(g,5,x,y,1.72,0.14,0.18,3.44);}
    }
    for i in 0..4{
        let x=0.61+1.14*i as f32;
        block(g,6,x,7.42,0.006,0.11,4.1,0.012);
    }
    glazing(g,-1.92,5.23,2.18,2.70,1.36,4);
    glazing(g,2.35,9.47,2.34,3.58,1.33,5);
    for i in 0..19{
        block(g,14,6.72,5.26,0.09+0.165*i as f32,3.34,0.15,0.151);
    }
    block(g,4,6.72,5.12,1.81,1.72,0.09,1.72);
    graphic(g,v(6.72,5.06,1.81),X*0.8,Z*0.8,2);
    block(g,4,2.24,5.08,4.33,6.44,0.21,1.43);
    graphic(g,v(2.24,4.964,4.33),X*3.16,Z*0.68,0);
    for x in [-2.64,7.1]{glazing(g,x,5.19,4.26,1.74,0.74,3);}
    for i in 0..4{
        let x=-0.62+1.91*i as f32;
        rod(g,v(x,5.12,5.03),v(x,4.55,5.22),0.032,4);
        block(g,4,x,4.54,5.18,0.45,0.29,0.1);
        block(g,9,x,4.54,5.115,0.36,0.22,0.042);
    }
    // Vented roof plant, exhaust and safety rails.
    for x in [-2.0,6.9]{
        block(g,14,x,7.6,5.54,2.1,1.6,0.96);
        for j in 0..6{block(g,4,x,6.78,5.23+0.115*j as f32,1.77,0.04,0.064);}
        for u in [-0.55,0.55]{
            let p=v(x+u,7.65,6.02);
            g.cylinder(p,0.39,0.14,16,m(4));
            g.cylinder(p+Z*0.14,0.30,0.04,16,m(14));
        }
    }
    for x in [7.98,8.44]{
        rod(g,v(x,8.8,5.),v(x,8.8,7.11),0.135,16);
        g.cylinder(v(x,8.8,7.11),0.21,0.12,12,m(4));
    }
    // Dispatch office and projecting bay-number sign.
    block(g,3,-8.7,5.2,1.9,4.,5.8,3.8);
    block(g,2,-8.7,2.23,0.54,4.05,0.22,1.08);
    block(g,4,-8.7,5.18,3.81,4.4,6.3,0.19);
    block(g,5,-8.7,2.02,3.79,4.48,0.12,0.17);
    glazing(g,-9.04,2.14,2.07,2.75,1.43,4);
    block(g,4,-6.97,1.98,2.48,1.82,0.25,2.07);
    graphic(g,v(-6.97,1.84,2.48),X*0.88,Z*0.99,1);
    block(g,4,-5.25,8.48,3.2,2.9,0.16,0.83);
    graphic(g,v(-5.25,8.383,3.2),X*1.41,Z*0.38,3);
    for x in [-6.6,-3.9]{rod(g,v(x,8.48,0.),v(x,8.48,3.46),0.063,4);}
}
fn equipment(g:&mut Geo){
    // Ribbed shipping container and lock bars.
    block(g,16,8.6,-2.6,1.35,2.6,5.,2.7);
    for i in 0..25{block(g,5,7.28,-5.+0.2*i as f32,1.33,0.08,0.115,2.48);}
    for x in [7.34,8.58,9.87]{
        block(g,4,x,-5.14,1.35,0.1,0.14,2.7);
        rod(g,v(x+0.19,-5.2,0.08),v(x+0.19,-5.2,2.61),0.03,18);
    }
    for z in [0.08,2.65]{block(g,4,8.6,-2.6,z,2.72,5.23,0.16);}
    for (x,y) in [(6.7,3.75),(-2.45,4.91)]{
        block(g,5,x,y,0.55,1.94,0.78,0.95);
        block(g,4,x,y,1.06,2.03,0.89,0.1);
        for j in 0..5{
            block(g,16,x,y-0.4,0.21+0.168*j as f32,1.78,0.048,0.145);
            block(g,18,x,y-0.43,0.26+0.168*j as f32,1.4,0.044,0.028);
        }
        for dx in [-0.39,0.05,0.34]{
            g.cylinder(v(x+dx,y,1.11),0.085,0.2,10,m(6));
            g.cylinder(v(x+dx,y,1.31),0.09,0.043,10,m(4));
        }
    }
    for (x,y,qty) in [(-7.55,-2.3,4),(-6.5,-1.95,3),(5.5,4.2,4),(-8.65,1.36,2)]{
        for i in 0..qty{
            let p=v(x,y,i as f32*0.29+0.145);
            g.torus(Transform::at(p,0.),0.35,0.145,24,8,m(17));
            for d in [-0.052,0.052]{g.torus(Transform::at(p+Z*d,0.),0.485,0.012,24,4,m(4));}
        }
    }
    for (x,y) in [(-6.,-2.42),(-7.2,1.39),(7.01,-0.56),(6.19,-0.51),(5.77,3.57)]{
        let p=v(x,y,0.);
        g.cylinder(p,0.3,0.87,16,m(5));
        for z in [0.03,0.26,0.63,0.85]{g.cylinder(p+Z*z,0.315,0.035,16,m(4));}
        g.cylinder(p+Z*0.39,0.302,0.122,16,m(20));
    }
    for (x,y) in [(-1.48,-2.88),(4.76,-2.88),(4.76,2.86),(-6.19,-3.33),(-5.57,-3.33),(6.03,-4.86)]{
        let p=v(x,y,0.);
        g.block(p+Z*0.04,v(0.48,0.48,0.08),0.15,m(17));
        for (lo,hi,slot) in [(0.08,0.31,5),(0.31,0.43,20),(0.43,0.56,5),(0.56,0.65,20),(0.65,0.76,5)]{
            g.pole(p+Z*lo,p+Z*hi,0.21-lo*0.22,0.21-hi*0.22,12,m(slot));
        }
    }
    for x in [-6.2,5.7]{
        let base=v(x,3.77,0.);
        rod(g,base,base+Z*3.9,0.05,4);
        for dx in [-0.21,0.21]{
            block(g,4,x+dx,3.77,3.94,0.4,0.18,0.28);
            block(g,9,x+dx,3.67,3.94,0.34,0.04,0.21);
        }
    }
}
fn skyline(g:&mut Geo){
    // Mountain rings have irregular silhouettes, overlapping foothills and snow caps.
    let mut rng=Rng(6507);
    for (layer,radius) in [(0,68.),(1,45.)]{
        let mut peaks=vec![];
        for i in 0..96{
            let a=TAU*i as f32/96.;
            let h=if layer==0{11.+5.*(a*7.).sin().abs()+rng.range(0.,7.)}
                else{6.+4.*(a*9.).cos().abs()+rng.range(0.,5.)};
            peaks.push(forward(a)*(radius+rng.range(-4.,4.))+Z*h);
        }
        for i in 0..96{
            let a=peaks[i];let b=peaks[(i+1)%96];
            let c=a.flat()*0.56-Z*0.08;let d=b.flat()*0.56-Z*0.08;
            let h=if layer==0{17.}else{16.};
            let mid=|p:V,q:V|q.lerp(p,(h/p.z).min(1.));
            let u=mid(a,c);let w=mid(b,d);
            g.tri(c,u,w,m(13+((i+layer)%2)as u32));g.tri(c,w,d,m(13));
            if a.z>h||b.z>h{g.face(u,a,b,w,m(15));}
        }
    }
    for i in 0..144{
        let a=TAU*i as f32/144.;
        let p=forward(a)*rng.range(18.5,30.);
        let h=rng.range(3.2,8.7);
        rod(g,p,p+Z*(h*0.8),0.12,16);
        for j in 0..4{
            let z=h*(0.16+0.173*j as f32);
            g.pole(p+Z*z,p+Z*(z+h*0.33),h*(0.204-j as f32*0.031),0.,8,m(11+((i+j)%2) as u32));
        }
    }
    // Roof trim and vertical joints articulate the existing room instances.
    for side in 0..4{
        let a=side as f32*TAU*0.25;
        for j in 0..4{
            let center=forward(a)*13.8+right(a)*(-10.2+6.8*j as f32);
            g.block(center+Z*2.53,v(6.9,6.94,0.24),a,m(4));
            for i in 0..6{
                let q=center+right(a)*(-3.32+i as f32*1.34)-forward(a)*3.48;
                g.block(q+Z*1.22,v(0.114,0.17,2.43),a,m(14));
            }
        }
    }
    // Riveted elevated reservoir and cross-braced supports.
    let t=v(-9.,10.1,0.);
    for j in 0..4{
        let a=TAU*(j as f32+0.5)/4.;
        let p=t+forward(a)*1.54;
        let q=t+forward(a+TAU/4.)*1.54;
        rod(g,p,p+Z*7.,0.092,4);
        for k in 0..2{
            let lo=Z*(0.16+3.38*k as f32);
            rod(g,p+lo,q+lo+Z*3.21,0.048,16);rod(g,q+lo,p+lo+Z*3.21,0.048,16);
        }
    }
    g.cylinder(t+Z*6.91,2.05,0.2,32,m(4));
    g.cylinder(t+Z*7.11,1.88,3.23,32,m(3));
    g.cylinder(t+Z*8.27,1.89,0.69,32,m(5));
    for z in [7.22,8.2,9.04,10.26]{g.cylinder(t+Z*z,1.945,0.09,32,m(4));}
    g.pole(t+Z*10.34,t+Z*11.44,2.17,0.13,32,m(16));
    g.cylinder(t+Z*11.44,0.13,0.18,12,m(19));
    // Sagging utility lines are separate from all accessible collision surfaces.
    for x in [-10.,9.9]{block(g,16,x,9.7,3.6,0.17,0.17,7.2);block(g,4,x,9.7,7.,0.2,1.32,0.14);}
    for dy in [-0.46,0.46]{
        let wire=|u:f32|v(-10.+19.9*u,9.7+dy,7.1-3.9*u*(1.-u));
        for i in 0..18{rod(g,wire(i as f32/18.),wire((i+1)as f32/18.),0.018,4);}
    }
}
fn yard()->Mesh{
    let mut g=Geo::default();
    pad(&mut g);shed(&mut g);equipment(&mut g);skyline(&mut g);
    g.validate().unwrap();
    let mut mesh=Mesh::default();
    for q in g.verts{
        // Invert the native placement conversion, including handedness.
        mesh.index.push(mesh.points.len() as u32);
        mesh.points.push([q.p.y*100.,q.p.x*100.,q.p.z*100.]);
        mesh.normals.push([q.n.y,q.n.x,q.n.z]);
        mesh.uv.push(q.uv);mesh.slots.push(q.color[2] as u16);
    }
    for t in g.idx.chunks_exact(3){mesh.triangles.push([t[0],t[2],t[1]]);}
    mesh.check().unwrap();mesh
}
fn main(){
    let args:Vec<_>=std::env::args_os().collect();
    assert_eq!(args.len(),4,"depot M64.sfp art output.sfp");
    let base=Book::open(fs::read(&args[1]).unwrap()).unwrap();
    // Accept any locally assembled M64 base with the locked rig shape. The
    // content id changes when the original presentation body is regenerated,
    // and a hard-coded id would prevent an authorized body refresh.
    let mut old=base.project(0).unwrap().assets;
    let site=yard();let triangles=site.triangles.len();
    let room=old.meshes.remove(3);let car=old.meshes.remove(2);
    let skin=old.skins.remove(&2).unwrap();
    assert_eq!(skin.bones.len(),46);
    let car_triangles=car.triangles.len();
    let src=include_str!("yard.game");let scene=Scene::parse(src).unwrap();
    let textures=scene.textures.iter().map(|t|fs::read(Path::new(&args[2]).join(Path::new(&t.path).file_name().unwrap())).unwrap()).collect();
    let assets=Assets{meshes:vec![site,car,room],textures,skins:[(1,skin)].into()};
    let (_,tape)=pilot::verify(&scene).unwrap();
    let bytes=archive::encode(src,&assets,&tape).unwrap();
    let book=Book::open(bytes.clone()).unwrap();
    let project=book.project(0).unwrap();
    let world=engine::runtime::scenery(&project).unwrap();
    let count=world.idx.len()/3;assert!(count>=1_000_000);
    fs::write(&args[3],bytes).unwrap();
    println!(r#"{{"content_id":"{:08x}","replay_ticks":{},"yard_triangles":{triangles},"static_triangles":{count},"vehicle_triangles":{car_triangles},"bones":46,"textures":3}}"#,book.content_id,tape.len());
}
