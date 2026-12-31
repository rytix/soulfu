// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Forest R1 draw-only models and independent viewport cutaways.
use crate::prelude::*;
use super::GatePanel;
use crate::graphics::gl;
use crate::world::room::RoomPlace;
use crate::world::room_light::RoomLight;
use std::sync::Arc;

type Point = [f32; 3];
type Bounds = [Point; 2];
#[derive(Clone, Copy)]
struct Corner { xyz: Point, normal: Point, uv: [f32; 2] }
struct Triangle { corners: [Corner; 3], group: usize }
struct ArtMesh {
    // The perimeter is an open mesh of panels and folded leaf cards, not a closed hull.
    perimeter: bool,
    // KZELF slot zero is the four open, leaf-tiled shop awnings.
    // It is not a closed hull and cannot use an inverted-hull outline.
    awning_roof: bool,
    two_sided: bool,
    textures: [Ptr; 4],
    slots: [Vec<Triangle>; 4],
    groups: Vec<Bounds>,
}
pub(super) struct ForestArt {
    pub(super) replaced: Arc<[u8]>,
    meshes: Vec<ArtMesh>,
    // Procedural draw-only panels, not part of the checksummed source DDD.
    gate_seams: Option<ArtMesh>,
}

struct Reader<'a> { data: &'a [u8], pos: usize }
impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self { Self { data, pos: 0 } }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        let bytes = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(bytes)
    }
    fn byte(&mut self) -> Option<u8> { self.take(1).map(|b| b[0]) }
    fn short(&mut self) -> Option<u16> { Some(u16::from_be_bytes(self.take(2)?.try_into().ok()?)) }
    fn long(&mut self) -> Option<u64> { Some(u64::from_be_bytes(self.take(8)?.try_into().ok()?)) }
    fn name(&mut self) -> Option<&'a str> {
        let bytes = self.take(8)?;
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        std::str::from_utf8(&bytes[..end]).ok()
    }
}
fn hash(data: &[u8]) -> u64 {
    data.iter().fold(14695981039346656037u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(1099511628211))
}
fn sub(a: Point, b: Point) -> Point { std::array::from_fn(|i| a[i]-b[i]) }
fn dot(a: Point, b: Point) -> f32 { a[0]*b[0]+a[1]*b[1]+a[2]*b[2] }
fn cross(a: Point,b: Point) -> Point { [a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]] }
fn unit(p: Point) -> Point { let d=dot(p,p).sqrt().max(0.00001); p.map(|v| v/d) }
fn bounds_hit(bounds: Bounds, from: Point, delta: Point) -> bool {
    let (mut near,mut far)=(0.0f32,1.0f32);
    for i in 0..3 {
        if delta[i].abs()<0.00001 {
            if from[i]<bounds[0][i]||from[i]>bounds[1][i] {return false;}
        } else {
            let a=(bounds[0][i]-from[i])/delta[i]; let b=(bounds[1][i]-from[i])/delta[i];
            near=near.max(a.min(b)); far=far.min(a.max(b)); if near>far {return false;}
        }
    }
    true
}
fn hits(tri: &Triangle, from: Point, d: Point) -> bool {
    let p=tri.corners.map(|c|c.xyz);
    let a=sub(p[1],p[0]); let b=sub(p[2],p[0]); let h=cross(d,b);
    let det=dot(a,h); if det.abs()<0.00001{return false;}
    let v=sub(from,p[0]); let u=dot(v,h)/det; let q=cross(v,a); let y=dot(d,q)/det;
    let t=dot(b,q)/det;
    u>=-0.0001 && y>=-0.0001 && u+y<=1.0001 && t>0.015 && t<0.998
}
impl ArtMesh {
    fn load(ddd: &[u8], textures: [Ptr;4], ids: &[Vec<u16>;4], groups: usize, place: &RoomPlace, perimeter: bool, awning_roof: bool) -> Option<Self> {
        let mut r=Reader::new(ddd);
        let scale=f32::from(r.short()?)/DDD_SCALE_WEIGHT;
        let _flags=r.short()?; r.byte()?;
        if r.byte()?!=1 || r.short()?!=1 {return None;}
        r.take(4)?;
        let nv=usize::from(r.short()?); let nu=usize::from(r.short()?);
        if r.short()?!=2 || r.short()?!=1 || nv==0 || nu==0 || groups==0 {return None;}
        let mut points=Vec::with_capacity(nv);
        for _ in 0..nv {
            let mut p=[0.;3]; for x in &mut p {*x=f32::from(r.short()? as i16)*scale;}
            r.take(3)?; points.push(place.apply(p));
        }
        let mut uv=Vec::with_capacity(nu);
        for _ in 0..nu {uv.push([f32::from(r.short()? as i16)/256.,f32::from(r.short()? as i16)/256.]);}
        let mut groups_bounds=vec![[[f32::INFINITY;3],[f32::NEG_INFINITY;3]];groups];
        let mut slots: [Vec<([usize;3],[usize;3],usize)>;4]=std::array::from_fn(|_|Vec::new());
        let mut normals=vec![[0.;3];nv];
        for slot in 0..4 {
            let count=if r.byte()?==0 {0}else{r.take(2)?;usize::from(r.short()?)};
            if count!=ids[slot].len(){return None;}
            for n in 0..count {
                let (mut v,mut t)=([0;3],[0;3]);
                for k in 0..3 {v[k]=usize::from(r.short()?);t[k]=usize::from(r.short()?);if v[k]>=nv||t[k]>=nu{return None;}}
                let group=usize::from(ids[slot][n]);if group>=groups{return None;}
                let p=v.map(|i|points[i]);let normal=cross(sub(p[1],p[0]),sub(p[2],p[0]));
                for k in v {for a in 0..3{normals[k][a]+=normal[a];groups_bounds[group][0][a]=groups_bounds[group][0][a].min(points[k][a]);groups_bounds[group][1][a]=groups_bounds[group][1][a].max(points[k][a]);}}
                slots[slot].push((v,t,group));
            }
        }
        if r.data.len().checked_sub(r.pos)?!=36 || groups_bounds.iter().flatten().flatten().any(|v|!v.is_finite()) {return None;}
        let normals:Vec<_>=normals.into_iter().map(unit).collect();
        let slots=slots.map(|slot|slot.into_iter().map(|(v,t,group)|Triangle{group,corners:std::array::from_fn(|k|Corner{xyz:points[v[k]],normal:normals[v[k]],uv:uv[t[k]]})}).collect());
        Some(Self{perimeter,awning_roof,two_sided:false,textures,slots,groups:groups_bounds})
    }
    fn hidden(&self, camera: Point, focus: &[Point]) -> Vec<bool> {
        let mut hidden=vec![false;self.groups.len()];
        for &p in focus {
            let d=sub(camera,p);
            let possible:Vec<_>=self.groups.iter().map(|&b|bounds_hit(b,p,d)).collect();
            for tri in self.slots.iter().flatten() {
                if possible[tri.group]&&!hidden[tri.group]&&hits(tri,p,d){hidden[tri.group]=true;}
            }
        }
        hidden
    }
    fn outlines_slot(&self, slot:usize) -> bool {
        !self.perimeter && !(self.awning_roof && slot==0)
    }
    fn textured_two_sided_slot(&self, slot:usize) -> bool {
        (self.perimeter && (slot>=2 || self.two_sided)) || (self.awning_roof && slot==0)
    }
    fn draw(&self, game:&Game, hidden:&[bool], outline:bool, size:f32, light:RoomLight) {
        // An inverted hull only outlines closed geometry. The perimeter is
        // open foliage, and the KZELF roof has 34 open boundary edges per
        // shop. Its reverse faces must be textured, not black hull faces.
        // Leave the other awning slots (trim, sign and lantern) unchanged.
        for (s, tris) in self.slots.iter().enumerate() {
            if outline && !self.outlines_slot(s) { continue; }
            let foliage = !outline && self.textured_two_sided_slot(s);
            if foliage {
                display_cull_off();
            }
            if !outline {display_pick_texture(game.localized_signage_texture(game.mem.u32(self.textures[s]+2)));}
            gl::begin(gl::TRIANGLES);
            let corners=tris.iter().filter(|t|!hidden[t.group]).flat_map(|t|t.corners.iter());
            if outline {
                gl::vertex_positions(corners.map(|c| std::array::from_fn(|i|c.xyz[i]+c.normal[i]*size)));
            } else {
                gl::colored_tex_vertices(corners.map(|c|{
                    let bright=(170.+dot(c.normal,[0.35,-0.35,0.6])*70.).clamp(85.,245.) as u8;
                    (c.xyz,c.uv,light.color(bright,c.xyz[2]))
                }));
            }
            gl::end();
            if foliage {
                display_cull_on();
            }
        }
    }
}
impl ForestArt {
    pub(super) fn load(game:&Game, number:usize, srf:&[u8], occ:&[u8], owners:&[u8], rotation:u16) -> Option<Self> {
        let index=game.sdf_find_filetype("FORARTR1",SDF_FILE_IS_DAT);
        if index==NULL{return None;}
        let mut r=Reader::new(game.sdf_file(index));
        if r.take(4)?!=b"FAR1"||r.byte()?!=18{return None;}
        let place=RoomPlace::new([0.;3],rotation);
        for _ in 0..18 {
            let room=usize::from(r.byte()?);let srf_hash=r.long()?;let occ_hash=r.long()?;let mask=r.take(32)?;
            let n=usize::from(r.byte()?);if n==0||n>2{return None;}
            let mut meshes=Vec::new();
            for _ in 0..n {
                let model=r.name()?;let ddd_hash=r.long()?;let mut tex=["";4];
                for t in &mut tex{*t=r.name()?;}
                let groups=usize::from(r.short()?);let mut ids:[Vec<u16>;4]=std::array::from_fn(|_|Vec::new());
                for slot in &mut ids {let c=usize::from(r.short()?);for _ in 0..c{slot.push(r.short()?);}}
                if room!=number{continue;}
                let idx=game.sdf_find_filetype(model,SDF_FILE_IS_DDD);
                if idx==NULL{return None;}
                let ddd=game.sdf_file(idx);if hash(ddd)!=ddd_hash{return None;}
                let mut textures=[NULL;4];
                for i in 0..4 {let idx=game.sdf_find_filetype(tex[i],SDF_FILE_IS_RGB);if idx==NULL{return None;}textures[i]=game.sdf_index_get_data(idx);if textures[i]==NULL{return None;}}
                meshes.push(ArtMesh::load(ddd,textures,&ids,groups,&place,model.starts_with("KZFM"),model=="KZELF")?);
            }
            if room==number {
                let end=u32::from_be_bytes(srf.get(52..56)?.try_into().ok()?) as usize;
                if hash(srf.get(..end)?)!=srf_hash||hash(occ)!=occ_hash||meshes.len()!=n{return None;}
                let replaced=owners.iter().map(|&v|if mask[v as usize/8]&(1<<(v%8))!=0{v}else{0}).collect::<Vec<_>>().into();
                return Some(Self{replaced,meshes,gate_seams:None});
            }
        }
        None
    }
    /// Reuse material zero of the real perimeter model (MPFMATA), not a
    /// fallback black wall or a new asset. Each narrow section has its own
    /// group, so ray-based camera cutaways cannot remove the whole jamb.
    pub(super) fn with_gate_panels(mut self, panels:Vec<GatePanel>) -> Self {
        if panels.is_empty() {return self;}
        let textures=self.meshes[0].textures;
        let mut groups=Vec::with_capacity(panels.len());
        let mut slots:[Vec<Triangle>;4]=std::array::from_fn(|_|Vec::new());
        for (group,p) in panels.into_iter().enumerate() {
            let normal=unit(cross(sub(p.xyz[1],p.xyz[0]),sub(p.xyz[2],p.xyz[0])));
            let mut bounds=[[f32::INFINITY;3],[f32::NEG_INFINITY;3]];
            for point in p.xyz {for axis in 0..3{
                bounds[0][axis]=bounds[0][axis].min(point[axis]);
                bounds[1][axis]=bounds[1][axis].max(point[axis]);
            }}
            groups.push(bounds);
            for tri in [[0,1,2],[0,2,3]] {
                slots[0].push(Triangle{group,corners:tri.map(|i|Corner{xyz:p.xyz[i],normal,uv:p.uv[i]})});
            }
        }
        self.gate_seams=Some(ArtMesh{perimeter:true,awning_roof:false,two_sided:true,textures,slots,groups});
        self
    }
    pub(super) fn visibility(&self,game:&Game) -> Vec<Vec<bool>> {
        let camera=game.mem.floats(CAMERA_XYZ);let mut focus=Vec::new();
        for i in 0..MAX_LOCAL_PLAYER as usize {
            if game.split.shown.is_some_and(|p|p!=i)||game.input.player_device_type[i]==0{continue;}
            let slot=game.mem.u16(LOCAL_PLAYER_CHARACTER+i as u32*2);
            if slot>=MAX_CHARACTER||game.object.main_character_on[slot as usize]==0{continue;}
            let actor=Character::nth(u32::from(slot));if game.mem[actor.hits()]==0{continue;}
            let p=[game.mem.get(actor.x()),game.mem.get(actor.y()),game.mem.get(actor.z())];
            focus.push([p[0],p[1],p[2]+1.2]);focus.push([p[0],p[1],p[2]+3.2]);
        }
        if focus.is_empty(){focus.push(game.mem.floats(TARGET_XYZ));}
        self.meshes.iter().chain(self.gate_seams.iter()).map(|mesh|mesh.hidden(camera,&focus)).collect()
    }
    pub(super) fn draw(&self,game:&Game,visibility:&[Vec<bool>],outline:bool,size:f32,light:RoomLight) {
        for (mesh,hidden) in self.meshes.iter().chain(self.gate_seams.iter()).zip(visibility) {mesh.draw(game,hidden,outline,size,light);}
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn ray_checks_real_panel_not_just_bounds(){
        let make=|xyz|Corner{xyz,normal:[0.,1.,0.],uv:[0.;2]};
        let tri=Triangle{corners:[[0.,5.,0.],[10.,5.,0.],[0.,5.,10.]].map(make),group:0};
        assert!(hits(&tri,[2.,0.,2.],[0.,10.,0.]));
        assert!(!hits(&tri,[8.,0.,8.],[0.,10.,0.]));
        assert!(!hits(&tri,[2.,0.,2.],[0.,4.,0.]));
    }
}


#[cfg(test)]
mod native_r1_tests {
    use super::*;
    use super::super::ROOMS;
    use crate::world::room::ROOM_HEIGHTMAP_SIZE;
    use crate::world::test_room::TestRoom;

    const OUTER: [usize;18] = [111,108,130,128,106,151,122,130,142,150,196,94,144,120,112,112,112,71];
    // Counts from the independently checked native DDD binaries, not the runtime DAT.
    const MODEL_FACES: [usize;18] = [3136+912,1626,2070,2180,1822,2280,1474,2072,1830,2388,2932,1318,1830,1378,2116,2152,1390,1708];

    fn room_art(room:&TestRoom)->&ForestArt {
        room.room.forest.as_ref().expect("Forest fixture").art.as_ref().expect("R1 art must activate")
    }
    fn heightmap(room:&TestRoom)->Vec<u8> {
        let buffer=room.common.roombuffer;
        let data=buffer+room.mem.u32(buffer+SRF_HEIGHTMAP_OFFSET);
        room.mem.slice(data,(ROOM_HEIGHTMAP_SIZE*ROOM_HEIGHTMAP_SIZE*2) as u32).to_vec()
    }
    #[test]
    fn forest_weapons_shop_three_target_stands_removed_native() {
        let mut room=TestRoom::new();
        let srf=room.file("ELFTWN0",SDF_FILE_IS_SRF);
        let walls=room.file("WALLSET0",SDF_FILE_IS_DDD);
        let removed=|v:u16| (14092..=14148).contains(&v) || (14187..=14225).contains(&v)
            || (14282..=14320).contains(&v);
        let mut read=srf+room.sdf_read_unsigned_int(srf+SRF_TRIANGLE_OFFSET);
        for slot in 0..32 {
            let count=room.sdf_read_unsigned_short(read);read+=2;
            match slot {
                6=>assert_eq!(count,1980),
                19=>assert_eq!(count,40),
                20=>assert_eq!(count,306),
                15=>assert_eq!(count,24,"four black shop apertures preserved"),
                _=>{}
            }
            for _ in 0..count {
                let ids=[0,4,8].map(|k|room.sdf_read_unsigned_short(read+k));
                assert!(!ids.into_iter().any(removed),"removed target geometry survived");
                read+=12;
            }
        }
        let group=srf+room.sdf_read_unsigned_int(srf+SRF_OBJECT_GROUP_OFFSET);
        assert_eq!(room.sdf_read_unsigned_short(group),1);
        assert_eq!(room.sdf_read_unsigned_short(group+2),19);
        for marker in 4..8 {
            let record=group+4+marker*22;
            assert_eq!(room.mem.slice(record,9),b"PSHOP.RUN");
        }
        room.map_enter_room(srf,walls,-1);
        assert_eq!(room_art(&room).meshes.len(),2,"updated exact Forest art hash must activate");
        assert_eq!(room_art(&room).meshes[1].slots[0].len(),296,"shop canopies preserved");
    }

    #[test]
    fn forest_r1_all_eighteen_maps_activate_and_fallback_preserves_physics() {
        let mut room=TestRoom::new();
        let walls=room.file("WALLSET0",SDF_FILE_IS_DDD);
        let dat=room.file("FORARTR1",SDF_FILE_IS_DAT);
        assert_eq!(room.mem.slice(dat,4),b"FAR1");
        for (number,name) in ROOMS.iter().enumerate() {
            let srf=room.file(name,SDF_FILE_IS_SRF);
            room.map_clear();
            assert!(room.map_add_room(srf,0.0,0.0,9000,0,0,3,MAP_ROOM_FLAG_OUTSIDE,0,11,65535,0));
            room.map_enter_room(srf,walls,0);
            let art=room_art(&room);
            let owners:std::collections::HashSet<_>=art.replaced.iter().copied().filter(|&v|v!=0).collect();
            assert_eq!(owners.len(),OUTER[number],"{name} outer owners");
            assert_eq!(art.meshes.len(),if number==0{2}else{1},"{name} models");
            assert!(art.meshes[0].perimeter, "{name}: open walls never use inverted hull");
            if number==0 {
                let awnings=&art.meshes[1];
                assert!(!awnings.perimeter && awnings.awning_roof);
                assert_eq!(awnings.slots[0].len(),296,"four original 74-face roof surfaces");
                assert!(!awnings.outlines_slot(0),"open canopy must not be filled by inverted hull");
                assert!(awnings.textured_two_sided_slot(0),"both canopy sides retain native roof material");
                assert_eq!(awnings.textures[0],room.file("MPFROOF",SDF_FILE_IS_RGB));
                for slot in 1..4 {
                    assert!(awnings.outlines_slot(slot),"retain trim, sign and lantern contours");
                    assert!(!awnings.textured_two_sided_slot(slot));
                }
            }
            let faces:usize=art.meshes.iter().flat_map(|m|m.slots.iter()).map(Vec::len).sum();
            assert_eq!(faces,MODEL_FACES[number],"{name} faces");
            assert!(art.meshes.iter().all(|m|m.textures.iter().all(|&t|t!=NULL)));
            let look=room.room.forest.as_ref().unwrap();
            let leaves=look.leaves.len();
            let pillars:Vec<_>=look.pillars().collect();
            if number==16 {
                assert!(!owners.contains(&113));
                assert!(look.trees.trees[112].is_empty(),"the removed shrine tree's three cylinders");
                assert!(!look.trees.trees[113].is_empty(),"the adjacent tree survives");
            }
            let terrain=heightmap(&room);
            let buffer=room.common.roombuffer;
            // Every changed raster cell must be covered by the projected
            // bounds of an exact replaced owner (quarter-foot raster padding).
            let mut allowed=vec![false;(ROOM_HEIGHTMAP_SIZE*ROOM_HEIGHTMAP_SIZE) as usize];
            let vertices=buffer+room.mem.u32(buffer+SRF_VERTEX_OFFSET)+2;
            let mut bounds=std::collections::BTreeMap::<u8,[[f32;2];2]>::new();
            for (i,&owner) in art.replaced.iter().enumerate().filter(|(_,v)|**v!=0) {
                let p=room.mem.floats::<3>(vertices+i as u32*26);
                let b=bounds.entry(owner).or_insert([[f32::INFINITY;2],[f32::NEG_INFINITY;2]]);
                for axis in [X,Y]{b[0][axis]=b[0][axis].min(p[axis]);b[1][axis]=b[1][axis].max(p[axis]);}
            }
            use crate::world::room::ROOM_HEIGHTMAP_PRECISION;
            let cell=|x:f32|((x*ROOM_HEIGHTMAP_PRECISION+(ROOM_HEIGHTMAP_SIZE>>1) as f32) as i32).clamp(0,ROOM_HEIGHTMAP_SIZE-1);
            for b in bounds.values(){
                for y in (cell(b[0][Y])-2).max(0)..=(cell(b[1][Y])+2).min(ROOM_HEIGHTMAP_SIZE-1){
                    for x in (cell(b[0][X])-2).max(0)..=(cell(b[1][X])+2).min(ROOM_HEIGHTMAP_SIZE-1){
                        allowed[(y*ROOM_HEIGHTMAP_SIZE+x) as usize]=true;
                    }
                }
            }
            let way=buffer+room.mem.u32(buffer+SRF_WAYPOINT_OFFSET);
            let count=room.mem[way] as u32;
            let points=room.mem.slice(way,2+count*8).to_vec();
            // Corrupt only the in-memory disposable fixture's manifest, not the on-disk archive.
            room.mem[dat]=0;
            room.map_enter_room(srf,walls,0);
            let fallback=room.room.forest.as_ref().unwrap();
            assert!(fallback.art.is_none(),"{name}: invalid/missing mapping must retain all legacy draw geometry");
            assert_eq!(fallback.leaves.len(),leaves,"{name}: identical closed portal decisions");
            assert_eq!(fallback.pillars().collect::<Vec<_>>(),pillars,"{name}: identical native physical pillars");
            assert!(fallback.border.is_empty(),"{name}: classic fallback has no R1 barrier");
            let classic=heightmap(&room);
            if number==0{assert_eq!(classic,terrain,"{name}: city unchanged");}
            else{
                for (i,(before,after)) in classic.chunks_exact(2).zip(terrain.chunks_exact(2)).enumerate(){
                    if before==after{continue;}
                    assert!(allowed[i],"{name}: terrain changed outside replaced-tree envelope at cell {i}");
                    let old=i16::from_le_bytes(before.try_into().unwrap());
                    let new=i16::from_le_bytes(after.try_into().unwrap());
                    assert!(new<=old||new==32767,"{name}: removed tree but raised terrain at cell {i}");
                }
            }
            let buffer=room.common.roombuffer;
            let way=buffer+room.mem.u32(buffer+SRF_WAYPOINT_OFFSET);
            assert_eq!(room.mem[way] as u32,count);
            assert_eq!(room.mem.slice(way,2+count*8),points.as_slice(),"{name}: exact native waypoints");
            room.mem[dat]=b'F';
            println!("{name}: {faces} new real model triangles; {} outer owners; physical + fallback PASS",owners.len());
        }
    }

    #[test]
    fn forest_golem_temple_stair_owner107_is_absent_and_native_lanes_open() {
        let mut room=TestRoom::new();
        let walls=room.file("WALLSET0",SDF_FILE_IS_DDD);
        let srf=room.file("JUNGLE03",SDF_FILE_IS_SRF);
        // Actual Golem arena (the only water-bearing variant) and its true
        // seven-foot temple staircase, x=-15.5..-8.5 and y=0..8.
        for x in [-12.0f32,-9.75] {
            for direction in [-1.0f32,1.0] {
                room.obj_setup();
                room.map_enter_room(srf,walls,-1);
                room.obj_setup();
                let look=room.room.forest.as_ref().unwrap();
                assert!(look.trees.trees[106].is_empty(),"removed tree has no occlusion cylinders");
                assert!(!look.trees.trees[105].is_empty(),"adjacent outer tree preserved");
                assert!(room_art(&room).replaced.iter().all(|&owner|owner!=107));
                let source=room.sdf_file(room.sdf_find_filetype("JUNGLE03",SDF_FILE_IS_SRF));
                let mut p=u32::from_be_bytes(source[48..52].try_into().unwrap()) as usize;
                for _ in 0..32 {
                    let count=u16::from_be_bytes(source[p..p+2].try_into().unwrap()) as usize;
                    p+=2;
                    for _ in 0..count {
                        for k in 0..3 {
                            let id=u16::from_be_bytes(source[p+k*4..p+k*4+2].try_into().unwrap());
                            assert_ne!(look.vertex_owner(id),107,"no phantom native tree face");
                        }
                        p+=12;
                    }
                }
                assert_eq!(p,u32::from_be_bytes(source[52..56].try_into().unwrap()) as usize);
                // Runtime stair heights must be the real ascending treads,
                // not a tree's trunk or a giant invisible step.
                let floor=|r:&TestRoom,y:f32|r.room_heightmap_height(r.common.roombuffer,x,y);
                let first=floor(&room,0.25);
                let last=floor(&room,7.65);
                assert!(last-first>4.0 && last-first<6.0,"native staircase {first}..{last}");
                let (start,end)=if direction>0.0{(0.25,7.65)}else{(7.65,0.25)};
                let z=floor(&room,start);
                let player=room.spawn_player([x,start],0);
                room.mem.set_floats(player.ptr(),&[x,start,z,x,start]);
                room.mem.set(player.floor_z(),z);
                room.mem.set(player.velocity(),[0.0;3]);
                // Initial facing is part of the native test spawn, like the
                // fortress stair fixture. A default +X spawn takes sixteen
                // frames to turn toward Y while already walking/falling.
                // Never modify position, spin or velocity after initialization.
                room.mem.set(player.spin(),if direction>0.0{16384}else{49152});
                room.point([0.0;2]);
                room.play(1);
                let initial_z=room.mem.get(player.z());
                // Exact slot9 source face0 is the upper landing triangle:
                // (-23.48046875,8),(-4.51953125,8),(-14,16), z=5.30078125.
                let upper_landing=|px:f32,py:f32| {
                    if !(8.0..=16.0).contains(&py) {return false;}
                    let t=(py-8.0)/8.0;
                    let left=-23.48046875+9.48046875*t;
                    let right=-4.51953125-9.48046875*t;
                    (left..=right).contains(&px)
                };
                let lane=|px:f32|px>-15.5 && px < -8.5;
                let mut tread_samples=0;
                let mut middle_samples=0;
                let mut trace=vec![];
                for frame in 0..300 {
                    let [px,py]=room.place(player);
                    if (py-end)*direction>=-0.15 {break;}
                    // Real player joystick feedback, not forced goto/pose.
                    // Anticipate native turn inertia with current lateral
                    // velocity and slow forward input when steering back.
                    let error=x-px;
                    let vx=room.mem.get(player.velocity_x());
                    let lateral=(1.4*error-4.0*vx).clamp(-0.85,0.85);
                    let forward=direction*(0.8-0.4*error.abs().min(1.0));
                    room.point([lateral,forward]);
                    room.play(1);
                    let [px,py]=room.place(player);
                    let here=room.room_heightmap_height(room.common.roombuffer,px,py);
                    if frame%5==0 || !lane(px) {
                        trace.push((frame,px,py,room.mem.get(player.z()),here,room.mem.get(player.spin()),lateral,forward));
                    }
                    // Restrict the actual 7ft tread lane, not the much wider
                    // landing beyond y=8. Native input can initially turn
                    // onto that true landing before descending, just as it
                    // can finish ascending there; verify both transitions.
                    if (0.0..=8.0).contains(&py) {
                        tread_samples+=1;
                        middle_samples+=usize::from((2.0..=6.0).contains(&py));
                        assert!(lane(px),"left native stair lane {x} dir={direction}: {px},{py}; {trace:?}");
                        assert!((first-0.75..=last+0.75).contains(&here),"non-stair collision surface {px},{py}: {here}");
                    } else if py>8.0 {
                        assert!(upper_landing(px,py) && (here-last).abs()<0.75,
                            "not on native upper landing: {px},{py} floor={here}; dir={direction}");
                    } else {
                        assert!(lane(px) && (here-first).abs()<0.75,
                            "not on dry supported bottom approach: {px},{py} floor={here}; dir={direction}");
                    }
                    assert!(here>room.room.room_water_level,"wet/pit ground {x} dir={direction}; {trace:?}");
                    assert!(room.mem.get(player.z())>room.room.room_water_level,"hero fell {x} dir={direction}; {trace:?}");
                    assert!(room.is_alive(player));
                }
                assert!(tread_samples>0 && middle_samples>0,"actual middle treads must be traversed x={x} dir={direction}; {trace:?}");
                room.point([0.0;2]);
                room.play(15);
                let [px,py]=room.place(player);
                assert!((py-end)*direction>=-0.15,"native staircase obstructed x={x} dir={direction} at {px},{py}; {trace:?}");
                let ground=room.room_heightmap_height(room.common.roombuffer,px,py);
                if py>8.0 {assert!(upper_landing(px,py),"final pose must remain on actual temple landing");}
                else {assert!(lane(px),"final pose must remain in native stair/bottom approach lane");}
                let expected=if direction>0.0{last}else{first};
                assert!((ground-expected).abs()<0.75,"must arrive on proper native landing at {px},{py}: {ground} vs {expected}");
                let final_z=room.mem.get(player.z());
                assert!((final_z-ground).abs()<0.85,"hero unsupported on native landing at {px},{py}; {trace:?}");
                assert!((final_z-initial_z)*direction>3.8,"hero must physically rise/descend staircase x={x} dir={direction}; {trace:?}");
                println!("native temple lane {x} dir={direction}: z={initial_z:.2}->{final_z:.2}, middle frames={middle_samples}, final={px:.2},{py:.2}");
                assert!(room.is_alive(player));
            }
        }
    }
    #[test]
    fn forest_r1_missing_binding_or_corrupt_model_falls_back_atomically() {
        let mut room=TestRoom::new();
        let srf=room.file("JUNGLE00",SDF_FILE_IS_SRF);
        let walls=room.file("WALLSET0",SDF_FILE_IS_RDY);
        room.map_enter_room(srf,walls,-1);
        assert!(room.room.forest.as_ref().unwrap().art.is_some());
        let ddd=room.file("KZFM01",SDF_FILE_IS_DDD);
        let original=room.mem[ddd];
        room.mem[ddd]=original^1;
        room.map_enter_room(srf,walls,-1);
        assert!(room.room.forest.as_ref().unwrap().art.is_none(),"a corrupt authored model cannot leave a hole in the old forest");
        room.mem[ddd]=original;
        // The R1 texture name is unavailable only in this disposable in-memory fixture.
        let rgb=room.sdf_find_filetype("MPFMATA",SDF_FILE_IS_RGB);
        assert_ne!(rgb,NULL);
        let letter=room.mem[rgb+8];
        room.mem[rgb+8]=b'Z';
        assert_eq!(room.sdf_find_filetype("MPFMATA",SDF_FILE_IS_RGB),NULL);
        room.map_enter_room(srf,walls,-1);
        assert!(room.room.forest.as_ref().unwrap().art.is_none(),"missing texture prevents the complete art layer activating");
        room.mem[rgb+8]=letter;
        room.map_enter_room(srf,walls,-1);
        assert!(room.room.forest.as_ref().unwrap().art.is_some(),"restoring assets recovers the complete layer");
    }

    #[test]
    fn forest_r1_real_model_groups_are_independent_per_split_view() {
        let mut room=TestRoom::new();
        let srf=room.file("JUNGLE00",SDF_FILE_IS_SRF);
        let walls=room.file("WALLSET0",SDF_FILE_IS_RDY);
        room.map_enter_room(srf,walls,-1);
        let (center,normal,group): (Point, Point, usize)={
            let mesh=&room_art(&room).meshes[0];
            let t=mesh.slots.iter().flatten().find(|t|{
                let p=t.corners.map(|c|c.xyz);
                let n=unit(cross(sub(p[1],p[0]),sub(p[2],p[0])));
                n[2].abs()<0.2 && dot(n,n)>0.9
            }).expect("real near-vertical wall panel");
            let p=t.corners.map(|c|c.xyz);
            (std::array::from_fn(|i|(p[0][i]+p[1][i]+p[2][i])/3.0),unit(cross(sub(p[1],p[0]),sub(p[2],p[0]))),t.group)
        };
        let a=room.spawn_player([0.0,0.0],0);
        let b=room.spawn_player([1.0,0.0],1);
        let camera:Point=std::array::from_fn(|i|center[i]+normal[i]*20.0);
        let focus:Point=std::array::from_fn(|i|center[i]-normal[i]*4.0);
        for (i,(ch,pos)) in [(a,focus),(b,camera)].into_iter().enumerate() {
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER+2*i as u32,ch.number());
            room.input.player_device_type[i]=PLAYER_DEVICE_KEYBOARD;
            room.mem.set_floats(ch.ptr(),&[pos[0],pos[1],pos[2]-1.2,pos[0],pos[1]]);
        }
        room.mem.set_floats(CAMERA_XYZ,&camera);
        room.split.shown=Some(0);
        let one=room_art(&room).visibility(&room);
        room.split.shown=Some(1);
        let two=room_art(&room).visibility(&room);
        room.split.shown=None;
        let both=room_art(&room).visibility(&room);
        assert!(one[0][group],"player one is on the obstructed side");
        assert!(!two[0][group],"player two's independent viewport stays intact");
        assert!(both[0][group],"shared mask contains player one's obstruction");
        room.split.shown=Some(0);
        assert_eq!(room_art(&room).visibility(&room),one,"no persistent mask leak");
        assert_eq!(room.mem.floats::<3>(CAMERA_XYZ),camera,"cutaway never moves the camera");
    }

    #[test]
    #[ignore="explicit opt-in CPU/offscreen native capture; run without default GPU feature"]
    fn forest_r1_six_native_cpu_capture() {
        use crate::graphics::camera::Camera;
        let mut room=TestRoom::new();
        let out=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/forest-r1-native-capture");
        std::fs::create_dir_all(&out).unwrap();
        let inputs=out.join("inputs.txt");let frames=out.join("frames.txt");
        std::fs::write(&inputs,"seed 5\n99999 end\n").unwrap();
        crate::playtest::start(inputs.to_str().unwrap(),frames.to_str().unwrap()).unwrap();
        assert!(room.display_setup((1280,720),false));
        assert!(!room.platform.uses_gpu_renderer(),"capture is software-only; use --no-default-features");
        room.display_load_all_textures();
        for index in 0..32 {
            let wave=room.file(&format!("MPWAWA{index:02}"),SDF_FILE_IS_RGB);
            let shimmer=room.file(&format!("MPSHIM{index:02}"),SDF_FILE_IS_RGB);
            room.water.texture_water[index]=room.mem.u32(wave+2);
            room.water.texture_shimmer[index]=room.mem.u32(shimmer+2);
        }
        crate::playtest::stop_recording_for_benchmark();
        room.display.line_mode=3;room.display.volumetric_shadows_on=false;
        room.engine.play_game_active=true;
        room.call("MAPGEN.SETUP",&[]);
        room.map.forest_quest.set_stage(3,2);
        room.map.forest_quest.set_stage(4,2);
        let hero=room.spawn_player([0.,0.],0);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER,hero.number());
        room.input.player_device_type[0]=PLAYER_DEVICE_KEYBOARD;
        for name in ["JUNGLE00","JUNGLE11","JUNGSHRN","ELFTWN0","JUNGBOS0","JUNGBOS1"] {
            let srf=room.file(name,SDF_FILE_IS_SRF);
            let number=(0..room.map.num_map_room as i32).find(|&n|room.map_get(n,MAP_ROOM_SRF)==Some(srf as i32)).unwrap();
            let from=crate::world::forest_tests::neighbors(&room,number)[0];
            room.call("MAPGEN.SETCURRENTROOM",&[from]);
            room.call("CDOOR.CHANGEROOM",&[number,0]);
            assert_eq!(room.map_get(0,MAP_ROOM_CURRENT),Some(number));
            assert!(!room_art(&room).meshes.is_empty());
            let rotation=room.map_get(number,MAP_ROOM_ROTATION).unwrap() as u16;
            let place=RoomPlace::new([0.;3],rotation);
            // Use the native room's central path/altar; otherwise a real native waypoint.
            let start=place.apply(if name=="JUNGSHRN"{[-10.,7.5,0.]}else{[0.,0.,0.]});
            let floor=room.room_heightmap_height(room.common.roombuffer,start[0],start[1]);
            if floor > -12.0 && floor < 20.0 {
                room.mem.set_floats(hero.ptr(),&[start[0],start[1],floor,start[0],start[1]]);
                room.mem.set_floats(hero.velocity_x().ptr(),&[0.;3]);
            }
            let [x,y]=room.place(hero);
            let z=room.mem.get(hero.z());
            for (tag,distance,pitch) in [("gameplay",35.,4500u16),("overview",72.,7600u16)] {
                let camera=Camera{turn:[27500u16.wrapping_sub(rotation),pitch],turn_add:[0;2],distance,wanted_distance:distance,target:[x,y,z+2.]};
                room.character_bone_frame_all();
                gl::skip(false);display_zbuffer_write_on();room.display_clear_buffers();
                room.display_look_from(&camera);display_texture_off();display_blend_off();display_shade_off();display_zbuffer_on();display_cull_on();
                room.draw_world();
                gl::show::<()>(|_,_|Ok(())).unwrap();
                crate::playtest::drawing::save_picture(out.join(format!("{name}-{tag}.bmp")).to_str().unwrap()).unwrap();
                gl::skip(true);
            }
        }
    }
}
