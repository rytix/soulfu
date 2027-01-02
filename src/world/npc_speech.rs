// Ambient, presentation-only greetings from living city residents.
// No scripts, messages, quests, inputs or network packets are mutated.
use crate::prelude::*;

const ENTER_RADIUS: f32 = 7.0;
const LEAVE_RADIUS: f32 = 10.0;
const HEIGHT_DIFF: f32 = 2.7;
const DURATION: u32 = 3200;
const COOLDOWN: u32 = 12000;
const PLAYER_GAP: u32 = 3800;

#[derive(Clone, Copy, Default)]
struct Visit {
    inside: bool,
    spoken_at: Option<u32>,
    variant: u8,
}
#[derive(Clone, Copy)]
struct Resident {
    name: [u8; 8],
    generation: u32,
    visits: [Visit; 4],
}
impl Default for Resident {
    fn default() -> Self { Self { name: [0;8], generation: 0, visits: [Visit::default();4] } }
}
#[derive(Clone, Copy)]
struct Bubble {
    actor: Character,
    script: [u8; 8],
    generation: u32,
    player: usize,
    started: u32,
    variant: u8,
    distance: f32,
}
pub struct State {
    room: Option<(bool,u16,u64)>,
    residents: [Resident;128],
    bubbles: [Option<Bubble>;4],
    last_spoken: [Option<u32>;4],
    last_game_frame: u32,
}
impl Default for State {
    fn default() -> Self {
        Self { room:None,residents:[Resident::default();128],bubbles:[None;4],
            last_spoken:[None;4],last_game_frame:0 }
    }
}

// Existing scripted residents only. Props, mannequins, magical books, doors,
// merchants' shop markers and monsters must remain silent. The dwarf warning
// remains a separate quest interaction, not invoked by these ambient lines.
fn known_resident(name: &[u8]) -> bool {
    matches!(name,
        b"CNKARMOR"|b"CNKELDR\0"|b"CNKELF\0\0"|b"CNKFARM\0"|
        b"CNKGRDN\0"|b"CNKGRDS\0"|b"CNKMARK\0"|b"CNKSMTH\0"|b"CNKTRAV\0"|
        b"CGNWORK\0"|b"CDQGUARD"|b"CDWFTOWN"|b"CDWSENT\0"|b"CWIZRES\0")
}

// Glyph bytes in the native =ASCII atlas, the same Latin-1 character slots
// used by PT-BR's .LAN catalogue. All other locales have an English fallback.
fn line(script: &[u8], pt: bool, variant:u8) -> &'static [&'static [u8]] {
    let varied=variant%2!=0;
    match (script,pt,varied) {
        (b"CNKARMOR",true,false) => &[b"Uma boa armadura",b"faz a diferen\xe7a."],
        (b"CNKARMOR",true,true) => &[b"Cuide da sua",b"prote\xe7\xe3o!"],
        (b"CNKARMOR",false,false) => &[b"Good armor makes",b"a difference."],
        (b"CNKARMOR",false,true) => &[b"Keep yourself",b"well protected!"],
        (b"CNKSMTH\0",true,false) => &[b"O fogo est\xe1 pronto."],
        (b"CNKSMTH\0",true,true) => &[b"Ferro quente,",b"m\xe3os firmes!"],
        (b"CNKSMTH\0",false,false) => &[b"The forge is ready."],
        (b"CNKSMTH\0",false,true) => &[b"Hot iron,",b"steady hands!"],
        (b"CNKFARM\0",true,false) => &[b"Dia bom para",b"uma colheita."],
        (b"CNKFARM\0",true,true) => &[b"N\xe3o esque\xe7a de",b"descansar."],
        (b"CNKFARM\0",false,false) => &[b"A fine day",b"for a harvest."],
        (b"CNKFARM\0",false,true) => &[b"Remember to rest."],
        (b"CNKMARK\0",true,false) => &[b"Bem-vindo",b"ao mercado!"],
        (b"CNKMARK\0",true,true) => &[b"Dia movimentado,",b"n\xe3o acha?"],
        (b"CNKMARK\0",false,false) => &[b"Welcome to",b"the market!"],
        (b"CNKMARK\0",false,true) => &[b"A busy day,",b"isn't it?"],
        (b"CNKGRDN\0"|b"CNKGRDS\0"|b"CDWSENT\0",true,false) => &[b"Fique atento",b"ao caminho."],
        (b"CNKGRDN\0"|b"CNKGRDS\0"|b"CDWSENT\0",true,true) => &[b"Estou de vigia."],
        (b"CNKGRDN\0"|b"CNKGRDS\0"|b"CDWSENT\0",false,false) => &[b"Keep an eye",b"on the road."],
        (b"CNKGRDN\0"|b"CNKGRDS\0"|b"CDWSENT\0",false,true) => &[b"I'm on watch."],
        (b"CNKELDR\0",true,false) => &[b"Sabedoria vem",b"com o tempo."],
        (b"CNKELDR\0",true,true) => &[b"Paci\xeancia,",b"jovem viajante."],
        (b"CNKELDR\0",false,false) => &[b"Wisdom comes",b"with time."],
        (b"CNKELDR\0",false,true) => &[b"Patience,",b"young traveler."],
        (b"CNKELF\0\0",true,false) => &[b"Bons ventos",b"na sua jornada."],
        (b"CNKELF\0\0",true,true) => &[b"Ou\xe7a a natureza."],
        (b"CNKELF\0\0",false,false) => &[b"Fair winds",b"on your journey."],
        (b"CNKELF\0\0",false,true) => &[b"Listen to nature."],
        (b"CNKTRAV\0",true,false) => &[b"Muitas estradas",b"ainda por conhecer."],
        (b"CNKTRAV\0",true,true) => &[b"Boa viagem!"],
        (b"CNKTRAV\0",false,false) => &[b"So many roads",b"still to travel."],
        (b"CNKTRAV\0",false,true) => &[b"Safe travels!"],
        (b"CGNWORK\0",true,false) => &[b"Cada engrenagem",b"tem seu lugar."],
        (b"CGNWORK\0",true,true) => &[b"Mais uma inven\xe7\xe3o!"],
        (b"CGNWORK\0",false,false) => &[b"Every cog has",b"its place."],
        (b"CGNWORK\0",false,true) => &[b"Another invention!"],
        (b"CDQGUARD",true,false) => &[b"Descanse",b"\xe0 sombra."],
        (b"CDQGUARD",true,true) => &[b"O sol n\xe3o perdoa."],
        (b"CDQGUARD",false,false) => &[b"Rest in the shade."],
        (b"CDQGUARD",false,true) => &[b"The sun is harsh."],
        (b"CDWFTOWN",true,false) => &[b"Que a pedra",b"seja firme."],
        (b"CDWFTOWN",true,true) => &[b"Trabalho duro",b"e bons amigos."],
        (b"CDWFTOWN",false,false) => &[b"May the stone",b"stand strong."],
        (b"CDWFTOWN",false,true) => &[b"Hard work,",b"good company."],
        (b"CWIZRES\0",true,false) => &[b"Sempre h\xe1 mais",b"a aprender."],
        (b"CWIZRES\0",true,true) => &[b"A magia exige",b"paci\xeancia."],
        (b"CWIZRES\0",false,false) => &[b"Always more",b"to learn."],
        (b"CWIZRES\0",false,true) => &[b"Magic takes",b"patience."],
        (_,true,_) => &[b"Boa jornada!"],
        (_,false,_) => &[b"Safe travels!"],
    }
}

fn elapsed(now:u32, start:u32)->u32 { now.wrapping_sub(start) }
fn nearby(a:[f32;3],b:[f32;3])->Option<f32>{
    if a.into_iter().chain(b).all(f32::is_finite) && (a[2]-b[2]).abs() <= HEIGHT_DIFF {
        Some((a[0]-b[0]).hypot(a[1]-b[1]))
    } else {None}
}

impl Game {
    fn npc_speech_players(&self)->[Option<[f32;3]>;4] {
        if self.network_guest_readonly() {
            let pos=self.network_guest_stats(1).filter(|s|s.hp>0).and_then(|_|self.network_guest_focus(1));
            return [None,pos,None,None];
        }
        std::array::from_fn(|p|{
            let id=self.mem.u16(LOCAL_PLAYER_CHARACTER+p as u32*2);
            if id>=MAX_CHARACTER || self.object.main_character_on[id as usize]==0 {return None;}
            let ch=Character::nth(id as u32);
            (self.mem[ch.hits()]>0 && self.mem[ch.team()]==TEAM_GOOD).then(||self.mem.get(ch.position()))
        })
    }
    fn npc_speech_actor(&self,idx:usize)->Option<([u8;8],[f32;3])> {
        if self.object.main_character_on[idx]==0 {return None;}
        let actor=Character::nth(idx as u32);
        if self.mem[actor.team()]!=TEAM_NEUTRAL || self.mem[actor.hits()]==0 || self.mem[actor.alpha()]<180 {return None;}
        let bytes=self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME+idx as u32*8,8);
        let name:[u8;8]=bytes.try_into().ok()?;
        known_resident(&name).then(||(name,self.mem.get(actor.position())))
    }

    /// Called from the ordinary render entry point, once per viewport if
    /// split is active. The latch and elapsed times make identical repeat
    /// visits within a rendered frame harmless.
    pub(crate) fn npc_speech_update_at(&mut self,now:u32) {
        let guest=self.network_guest_readonly();
        if !guest && !self.engine.play_game_active {self.npc_speech=State::default();return;}
        if guest && self.network_guest_stamp().is_none(){self.npc_speech=State::default();return;}
        let (room,revision)=if guest {self.network_guest_stamp().unwrap()}else{(self.map.map_current_room,0)};
        let key=(guest,room,revision);
        let frame=self.engine.main_game_frame;
        if self.npc_speech.room!=Some(key) || (!guest && frame<self.npc_speech.last_game_frame) {
            self.npc_speech=State::default();
            self.npc_speech.room=Some(key);
        }
        self.npc_speech.last_game_frame=frame;
        if !guest && self.engine.pause_active!=0{return;}
        let players=self.npc_speech_players();
        let mut candidates:[Option<Bubble>;4]=[None;4];
        for idx in 0..128 {
            let Some((name,pos))=self.npc_speech_actor(idx)else{
                self.npc_speech.residents[idx]=Resident::default();
                continue;
            };
            let generation=self.encounter.id(idx as u16).generation;
            let record=&mut self.npc_speech.residents[idx];
            if record.name!=name || record.generation!=generation {*record=Resident{name,generation,..Resident::default()};}
            for p in 0..4 {
                let visit=&mut record.visits[p];
                let distance=players[p].and_then(|player|nearby(pos,player));
                let was_inside=visit.inside;
                if distance.is_none_or(|d|d>LEAVE_RADIUS){visit.inside=false;}
                if distance.is_some_and(|d|d<=ENTER_RADIUS){visit.inside=true;}
                if was_inside || !visit.inside {continue;}
                if visit.spoken_at.is_some_and(|t|elapsed(now,t)<COOLDOWN) ||
                    self.npc_speech.last_spoken[p].is_some_and(|t|elapsed(now,t)<PLAYER_GAP) {continue;}
                let distance=distance.unwrap();
                if candidates[p].is_none_or(|old|distance<old.distance) {
                    candidates[p]=Some(Bubble{actor:Character::nth(idx as u32),script:name,generation,player:p,
                        started:now,variant:visit.variant,distance});
                }
            }
        }
        for p in 0..4 {
            if let Some(b)=self.npc_speech.bubbles[p] {
                let valid=self.npc_speech_actor(b.actor.number()as usize).is_some_and(|(name,pos)|
                    name==b.script && self.encounter.id(b.actor.number()).generation==b.generation && players[p].and_then(|pl|nearby(pos,pl)).is_some_and(|d|d<=LEAVE_RADIUS));
                if !valid || elapsed(now,b.started)>=DURATION {self.npc_speech.bubbles[p]=None;}
            }
            if let Some(b)=candidates[p] {
                let visit=&mut self.npc_speech.residents[b.actor.number()as usize].visits[p];
                visit.spoken_at=Some(now);
                visit.variant=visit.variant.wrapping_add(1);
                self.npc_speech.last_spoken[p]=Some(now);
                self.npc_speech.bubbles[p]=Some(b);
            }
        }
    }

    fn npc_speech_visible(&self)->Vec<Bubble>{
        let view=if self.network_guest_readonly(){Some(1)}else{self.split.shown};
        let mut seen=[false;128];
        let mut bubbles=Vec::with_capacity(4);
        for b in self.npc_speech.bubbles.iter().flatten().copied() {
            if view.is_some_and(|p|p!=b.player) || seen[b.actor.number()as usize]{continue;}
            seen[b.actor.number()as usize]=true;
            bubbles.push(b);
        }
        bubbles.sort_by(|a,b|a.distance.total_cmp(&b.distance));
        // Shared-screen parties can enter separate greetings at once. Limit
        // the overlay to two lines of dialogue bubbles, not four giant panels.
        bubbles.truncate(2);
        bubbles
    }

    #[cfg(test)]
    pub(crate) fn npc_speech_active_for_test(&self)->Vec<(Character,usize)>{
        self.npc_speech_visible().into_iter().map(|b|(b.actor,b.player)).collect()
    }

    /// Compact world-facing panel and tail; native font, no modal window.
    /// The world depth test still occludes NPCs behind solid walls.
    pub(crate) fn draw_npc_speech(&mut self) {
        self.npc_speech_update_at(ticks());
        let bubbles=self.npc_speech_visible();
        if bubbles.is_empty() || self.display.texture_ascii==0{return;}
        let side=[self.mem.f32(ROTATE_CAMERA_MATRIX),self.mem.f32(ROTATE_CAMERA_MATRIX+16),self.mem.f32(ROTATE_CAMERA_MATRIX+32)];
        let up=[self.mem.f32(ROTATE_CAMERA_MATRIX+8),self.mem.f32(ROTATE_CAMERA_MATRIX+24),self.mem.f32(ROTATE_CAMERA_MATRIX+40)];
        let font=self.display.texture_ascii;
        let pt=self.engine.user_language==6;
        let glyph=0.70;
        for b in bubbles {
            let lines=line(&b.script,pt,b.variant);
            let len=lines.iter().map(|l|l.len()).max().unwrap_or(1);
            let half=glyph*len as f32*0.5+0.34;
            let h=lines.len()as f32*glyph+0.35;
            let mut center=self.mem.get(b.actor.position());
            center[2]+=f32::from(self.mem[b.actor.height()]).max(1.)+0.85;
            let vertex=|x:f32,y:f32|{
                let q:[f32;3]=std::array::from_fn(|i|center[i]+x*side[i]+y*up[i]);
                gl::vertex3f(q[0],q[1],q[2]);
            };
            gl::with_world_overlay(false,true,||{
                // An inset warm border with opaque dark fill, matching SoulFu UI.
                for (pad,color) in [(0.0,[38,25,15,240]),(0.055,[208,168,102,250]),(0.115,[25,20,18,238])]{
                    gl::color4ub(color[0],color[1],color[2],color[3]);
                    gl::begin(gl::TRIANGLE_FAN);
                    for (x,y) in [(-half+pad,pad),(half-pad,pad),(half-pad,h-pad),(-half+pad,h-pad)] {vertex(x,y);}
                    gl::end();
                }
                gl::color4ub(38,25,15,240);gl::begin(gl::TRIANGLE_FAN);
                for (x,y) in [(-0.35,0.05),(0.35,0.05),(0.0,-0.34)]{vertex(x,y);}
                gl::end();
            });
            gl::with_world_overlay(true,true,||{
                gl::bind_texture(gl::TEXTURE_2D,font);
                gl::color4ub(255,247,226,255);
                for (i,l) in lines.iter().enumerate(){
                    let y=h-0.16-i as f32*glyph;
                    let start=-(l.len()as f32)*glyph*0.5;
                    for (n,&c) in l.iter().enumerate(){
                        if c==b' ' {continue;}
                        let x=start+n as f32*glyph;
                        let u=f32::from(c&15)/16.;let v=f32::from(c>>4)/16.;
                        gl::begin(gl::TRIANGLE_FAN);
                        for (ox,oy,tu,tv) in [(0.,0.,u,v),(glyph,0.,u+0.0625,v),
                            (glyph,-glyph,u+0.0625,v+0.0625),(0.,-glyph,u,v+0.0625)]{
                            gl::tex_coord2f(tu,tv);vertex(x+ox,y+oy);
                        }
                        gl::end();
                    }
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::test_room::TestRoom;

    #[test]
    fn resident_greetings_native_approach_no_window_and_hysteresis() {
        let mut r=TestRoom::new();
        r.call("MAPGEN.SETUP",&[]);
        r.call("MAPGEN.SETCURRENTROOM",&[0]);
        let resident=(0..128).find_map(|i|r.npc_speech_actor(i).map(|(n,p)|(Character::nth(i as u32),n,p))).unwrap();
        let (npc,script,[x,y,z])=resident;
        let hero=r.spawn_player([x,y],4);
        r.engine.play_game_active=true;
        let count=r.object.main_used_window_count;
        // Use the actual loaded actor roster; isolate the test resident from
        // nearby residents without changing the campaign map or its scripts.
        for i in 0..128 {
            if i!=npc.number()as usize && r.npc_speech_actor(i).is_some(){r.mem[Character::nth(i as u32).alpha()]=0;}
        }
        r.mem.set(hero.position(),[x+14.,y,z]);
        r.npc_speech_update_at(100);
        assert!(r.npc_speech_visible().is_empty());
        r.mem.set(hero.position(),[x+4.,y,z]);
        r.npc_speech_update_at(200);
        let first=r.npc_speech_visible();
        assert_eq!(first.len(),1);assert_eq!(first[0].actor,npc);assert_eq!(first[0].script,script);
        assert_eq!(r.object.main_used_window_count,count);
        for now in 201..3500{r.npc_speech_update_at(now);}
        assert!(r.npc_speech_visible().is_empty());
        // Remaining in range and jittering between the two radii doesn't repeat.
        r.mem.set(hero.position(),[x+8.,y,z]);r.npc_speech_update_at(13000);
        r.mem.set(hero.position(),[x+5.,y,z]);r.npc_speech_update_at(14000);
        assert!(r.npc_speech_visible().is_empty());
        // Leaving and reentering after cooldown produces the next phrase.
        r.mem.set(hero.position(),[x+13.,y,z]);r.npc_speech_update_at(14100);
        r.mem.set(hero.position(),[x+4.,y,z]);r.npc_speech_update_at(14200);
        let second=r.npc_speech_visible();assert_eq!(second.len(),1);assert_eq!(second[0].variant,1);
        assert_ne!(line(&script,true,0),line(&script,true,1));
        assert_ne!(line(&script,true,0),line(&script,false,0));
        assert_eq!(r.object.main_used_window_count,count);
    }

    #[test]
    fn resident_greetings_split_independent_and_excludes_props_or_height() {
        let mut r=TestRoom::new();
        let h0=r.spawn_player([20.,0.],0);
        let h1=r.spawn_player([0.,0.],4);
        r.mem.set_u16(LOCAL_PLAYER_CHARACTER,h0.number());r.mem.set_u16(LOCAL_PLAYER_CHARACTER+2,h1.number());
        let a=r.spawn("CNKARMOR",[0.,4.],TEAM_NEUTRAL,0);
        let b=r.spawn("CGNWORK",[20.,4.],TEAM_NEUTRAL,0);
        let display=r.spawn("CGNARMR",[0.,2.],TEAM_NEUTRAL,0);
        let hostile=r.spawn("CRAT",[0.,1.],TEAM_MONSTER,0);
        r.engine.play_game_active=true;
        let z0=r.mem.get(b.z());let z1=r.mem.get(a.z());
        r.mem.set(h0.z(),z0+6.);
        r.mem.set(h1.z(),z1);
        r.npc_speech_update_at(100);
        r.split.shown=Some(0);assert!(r.npc_speech_visible().is_empty());
        r.split.shown=Some(1);assert_eq!(r.npc_speech_visible()[0].actor,a);
        assert!(r.npc_speech_actor(display.number()as usize).is_none());
        assert!(r.npc_speech_actor(hostile.number()as usize).is_none());
        r.mem.set(h0.z(),z0);r.npc_speech_update_at(101);
        r.split.shown=Some(0);assert_eq!(r.npc_speech_visible()[0].actor,b);
        r.split.shown=None;assert_eq!(r.npc_speech_visible().len(),2);
        // A new room must not inherit a previous actor's active bubble.
        r.map.map_current_room=r.map.map_current_room.wrapping_add(1);
        r.mem.set(h0.position(),[45.,45.,0.]);r.mem.set(h1.position(),[45.,45.,0.]);
        r.npc_speech_update_at(102);assert!(r.npc_speech_visible().is_empty());
    }
}
