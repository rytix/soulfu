// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Opt-in CPU balance measurements, not pass/fail DPS targets.
//! No window, GPU, production behavior, personal saves, artificial target HP
//! or invulnerability, forced independent damage, or mana replenishment.
use crate::prelude::*;
use super::{arcane, damage::BalanceProbeHit, test_room::TestRoom};

const SOLDIER:u8=0;
const WIZARD:u8=1;
const ELF:u8=4;
const DWARF:u8=6;
const SHORT:u16=144;
const DRAGON:u16=176;
const BOW_MAGIC:u16=57;
const LONGBOW:u16=60;
const WILDWOOD:u16=288;

#[derive(Clone,Copy)]
struct Scenario {
    label: &'static str,
    class: u8,
    level: u8,
    item: u16,
    hand: u8,
    ranged: bool,
}

#[derive(Clone,Copy)]
struct Initial {
    stats:[u8;5],
    target_hp:u8,
    target_def:[i8;7],
    hero_hp:u8,
    mana:u8,
    arrows:u16,
}

fn stats(room:&TestRoom,h:Character)->[u8;5] {
    [h.hits_max(),h.mana_max(),h.strength(),h.dexterity(),h.intelligence()].map(|f|room.mem[f])
}

fn arrows(room:&TestRoom,h:Character)->u16 {
    (0..16).map(|i|room.mem.item(h.item(i)))
        .filter(|id|(10..=19).contains(id)).map(|id|20-id).sum()
}

fn configure(room:&mut TestRoom, h:Character, scenario:Scenario) {
    let before=stats(room,h);
    assert_eq!(room.mem[h.level()],1,"actual level-one start");
    if scenario.level==8 {
        // The actual campaign awards +5 HP and five assignable points for
        // each of seven levels. Keep that legal budget, even for worst rolls.
        let mut budget=35u8;
        let (str_add,dex_add,int_add,mana_add)=match scenario.class {
            SOLDIER=>{
                let dex=30u8.saturating_sub(before[3]);
                budget-=dex;
                (budget,dex,0,0)
            }
            ELF=>{
                let dex=45u8.saturating_sub(before[3]);
                budget-=dex;
                (budget,dex,0,0)
            }
            DWARF=>{
                let strength=35u8.saturating_sub(before[2]);
                budget-=strength;
                (strength,budget,0,0)
            }
            WIZARD=>{
                let intelligence=50u8.saturating_sub(before[4]);
                budget-=intelligence;
                (0,0,intelligence,budget)
            }
            _=>panic!("no legal allocation defined for this class"),
        };
        assert_eq!(u16::from(str_add)+u16::from(dex_add)+u16::from(int_add)+u16::from(mana_add),35);
        room.mem[h.strength()]=before[2]+str_add;
        room.mem[h.dexterity()]=before[3]+dex_add;
        room.mem[h.intelligence()]=before[4]+int_add;
        room.mem[h.mana_max()]=before[1]+mana_add;
        room.mem[h.hits_max()]=before[0]+35;
        room.mem[h.hits()]=before[0]+35;
        room.mem[h.level()]=8;
        room.mem[h.stat_points()]=0;
        room.mem.set(h.experience(),5700);
        assert!(stats(room,h).into_iter().skip(1).all(|s|s<=50));
    }
    if scenario.class==WIZARD {
        if scenario.level==8 {
            room.equip(h,0,369);
            room.equip(h,1,364);
        }
        room.arcane_tick(h);
        room.mem[h.mana()]=room.mem[h.mana_max()];
        // Acquire and learn just the requested legal page, using the same
        // native journal discovery/learning transitions. No Test Game cheats.
        let n=h.number() as i32;
        let item=i32::from(scenario.item);
        let page=i32::from(arcane::page(scenario.item).unwrap());
        if room.arcane_get(n,100+page)==0 {
            assert!(room.arcane_set(n,0,item),"discover page {item}");
        }
        if room.arcane_get(n,100+page)==2 {
            assert!(room.arcane_set(n,1,item),"learn page from legal book {item}");
        }
        assert_eq!(room.arcane_get(n,100+page),3);
        assert!(room.arcane_set(n,15,item),"assign page to the ordinary book tap");
        let needs=room.item.types.get(item).unwrap();
        assert!(room.mem[h.intelligence()]>=needs.intelligence);
    } else {
        room.equip(h,scenario.hand,scenario.item);
        let needs=room.item.types.get(i32::from(scenario.item)).unwrap();
        assert!(room.mem[h.strength()]>=needs.strength && room.mem[h.dexterity()]>=needs.dexterity);
        assert_ne!(room.call("CLASSES.CANUSE",&[h.ptr() as i32,i32::from(scenario.item)]),0);
        if scenario.class==ELF && scenario.level==8 {
            // Four ordinary purchased ten-arrow quivers, finite and consumed
            // by PARROW. Early Elf retains exactly its native starter arrows.
            for i in 0..4 { room.mem.set_item(h.item(i),10); }
        }
    }
    room.run_function(h,FAST_FUNCTION_MODELSETUP);
    room.run_function(h,FAST_FUNCTION_DEFENSERATING);
}

fn setup(room:&mut TestRoom,scenario:Scenario,target:&str,moving:bool,seed:i32)->(Character,Character,Initial) {
    room.damage.balance_probe=None;
    room.obj_setup();
    room.sound.stop_sounds();
    room.engine.main_game_frame=0;
    room.engine.main_video_frame=seed as u32;
    assert!(room.random_setup(seed));
    room.set_water(WATER_TYPE_WATER,-50.0);
    room.input.player_device_type=[PLAYER_DEVICE_KEYBOARD,0,0,0];
    for i in 0..4 {room.mem.set_u16(LOCAL_PLAYER_CHARACTER+i*2,MAX_CHARACTER);}
    let start=if scenario.ranged {[0.0,-12.0]} else {[0.0,-5.0]};
    let h=room.spawn_player(start,scenario.class);
    // Raw TestRoom.spawn_player creates a CPLAYER actor before the normal
    // selection window's binding.level=1 step. Reproduce WSTATUS.SRC's
    // fresh-game initialization; no experience, stat points, or gear bonus.
    room.mem[h.level()]=1;
    room.mem[h.stat_points()]=0;
    room.mem.set(h.experience(),0);
    configure(room,h,scenario);
    room.mem.set(h.ai_timer(),0);
    room.mem.set(h.goto(),start);
    room.mem.set(h.spin(),16384);
    let foe=room.spawn(target,[0.0,0.0],TEAM_MONSTER,0);
    room.mem.set(foe.spin(),49152);
    if !moving {room.mem.set(foe.ai_timer(),60000);}
    // Let real actor setup/matrices settle before tracking. No changes to
    // enemy max HP, defenses, status susceptibility or attack parameters.
    room.run(2);
    let initial=Initial {
        stats:stats(room,h),
        target_hp:room.mem[foe.hits()],
        target_def:std::array::from_fn(|i|room.mem[foe.defense(i as u32)] as i8),
        hero_hp:room.mem[h.hits()],
        mana:room.mem[h.mana()],
        arrows:arrows(room,h),
    };
    assert!(initial.target_hp>0 && initial.target_hp<255);
    room.damage.balance_probe=Some(Vec::new());
    (h,foe,initial)
}

fn live(room:&TestRoom,ch:Character)->bool {
    room.is_alive(ch) && room.mem[ch.hits()]>0
}

fn hp(room:&TestRoom,ch:Character)->u8 {
    if room.is_alive(ch) {room.mem[ch.hits()]} else {0}
}

// Deterministic simple aim policy: when ready, face actual current target
// (perfect aim upper bound); melee closes on native goto, ranged holds
// ground without evasion. No snapping position or attack frame, no autoheal.
fn face(room:&mut TestRoom,h:Character,foe:Character)->(f32,bool) {
    let a=room.place(h);
    let b=room.place(foe);
    let dx=b[X]-a[X];let dy=b[Y]-a[Y];
    let range=dx.hypot(dy);
    let front=room.mem.get(h.front());
    if range<0.01 {return (range,true);}
    let toward=(front[X]*dx+front[Y]*dy)/range;
    if toward<0.94 {
        room.mem.set(h.spin(),(dy.atan2(dx)*65536.0/std::f32::consts::TAU) as i32 as u16);
    }
    (range,toward>=0.94)
}

fn ready(room:&TestRoom,h:Character,hand:u8)->bool {
    let action=room.mem[h.action()];
    // The caller also checks native per-hand reload below.
    hand<2 && (matches!(action,ACTION_STAND|ACTION_WALK|ACTION_JUMP) || action==ACTION_DOUBLE as u8)
}

fn try_weapon(room:&mut TestRoom,h:Character,foe:Character,s:Scenario)->bool {
    if !ready(room,h,s.hand) {return false;}
    let reload=if s.hand==0 {room.mem.get(h.reload_left_timer())} else {room.mem.get(h.reload_right_timer())};
    let p=room.place(h);
    let target=room.place(foe);
    let (range,facing)=face(room,h,foe);
    if !s.ranged && range>3.9 {
        // Close to sword range through the actual native movement/collision.
        let d=(range-2.2)/range;
        room.mem.set(h.goto(),[p[X]+(target[X]-p[X])*d,p[Y]+(target[Y]-p[Y])*d]);
        return false;
    }
    room.mem.set(h.goto(),p);
    if !facing || reload!=0 || (s.ranged && arrows(room,h)==0) {return false;}
    room.press(h,s.hand);
    room.release(h,s.hand);
    let action=room.mem[h.action()];
    if s.ranged {action==ACTION_FIRE_BEGIN as u8} // native bow action 27
    else {(ACTION_BASH_LEFT..=ACTION_SLASH_RIGHT).contains(&action)}
}

fn try_spell(room:&mut TestRoom,h:Character,foe:Character,id:u16)->bool {
    // Native book tap enters normal spell callback; if a cursor opens,
    // put its actual cursor on the currently visible target and perform a
    // second distinct tap. Neither the damage nor field is spawned directly.
    let before=room.mem[h.mana()];
    room.mem.set(h.ai_timer(),0);
    room.press(h,0);
    room.release(h,0);
    if room.arcane_target_active(h) {
        room.run(1);
        if !room.arcane_target_active(h) {return false;}
        let p=room.place(h);
        let target=room.place(foe);
        if id==250 {
            room.mem[h.last_waypoint()]=(128.0+(target[X]-p[X])/0.2).round().clamp(0.0,255.0) as u8;
            room.mem[h.next_waypoint()]=(128.0+(target[Y]-p[Y])/0.2).round().clamp(0.0,255.0) as u8;
            room.mem.set(h.target(),MAX_CHARACTER);
        } else if id==375 {
            room.mem.set(h.target(),foe.number());
        }
        room.mem.set(h.ai_timer(),0);
        room.press(h,0);
        room.release(h,0);
    }
    room.mem[h.mana()]<before
}

fn summary(room:&mut TestRoom,scenario:Scenario,target:&str,moving:bool,seed:i32,
    h:Character,foe:Character,i:Initial,ticks:u32,accepted:u32,net_mana:u8,arrows_spent:u16,travel:f32) {
    let final_hp=hp(room,foe);
    let lost=i.target_hp.saturating_sub(final_hp);
    let hero_final=hp(room,h);
    let log=room.damage.balance_probe.take().unwrap();
    let hits:Vec<&BalanceProbeHit>=log.iter().filter(|e|e.victim==foe.number() && e.attacker==h.number()
        && e.hp_before>e.hp_after).collect();
    let zero=log.iter().filter(|e|e.victim==foe.number()&&e.attacker==h.number()&&e.hp_before==e.hp_after).count();
    let total:u32=hits.iter().map(|e|u32::from(e.hp_before-e.hp_after)).sum();
    let burn=room.file("PBURNING",SDF_FILE_IS_RUN);
    let secondary=hits.iter().filter(|e|e.source_script==burn).count();
    let direct=hits.len()-secondary;
    let dps=60.0*f32::from(lost)/(ticks.max(1) as f32);
    let efficiency=if net_mana>0 {f32::from(lost)/f32::from(net_mana)} else {0.0};
    let mana_end=if room.is_alive(h){room.mem[h.mana()]}else{0};
    let hits_per_action=if accepted>0 {direct as f32/accepted as f32} else {0.0};
    let arrow_hit_rate=if arrows_spent>0 {100.0*direct as f32/f32::from(arrows_spent)}else{0.0};
    let result=if final_hp==0 {"target_defeated"}else if hero_final==0 {"hero_defeated"}else {"censored"};
    let fields=vec![
        scenario.label.to_string(),seed.to_string(),target.to_string(),moving.to_string(),
        scenario.level.to_string(),scenario.item.to_string(),format!("{:?}",i.stats),format!("{:?}",i.target_def),
        i.target_hp.to_string(),final_hp.to_string(),i.hero_hp.to_string(),hero_final.to_string(),ticks.to_string(),
        accepted.to_string(),direct.to_string(),secondary.to_string(),zero.to_string(),total.to_string(),
        i.mana.to_string(),net_mana.to_string(),mana_end.to_string(),arrows_spent.to_string(),
        format!("{travel:.2}"),format!("{dps:.2}"),format!("{hits_per_action:.2}"),format!("{arrow_hit_rate:.2}"),
        format!("{efficiency:.2}"),result.to_string()
    ];
    println!("PROBE|{}",fields.join("|"));
    // Poison/other native status can bypass damage_character; reconcile rather
    // than silently attributing every lost point to a direct projectile.
    println!("PROBE_HP|{}|{}|{}|{:?}|lost={}|logged={}|unlogged_or_healing={}",scenario.label,seed,target,moving,lost,total,i32::from(lost)-total as i32);
    for e in hits {
        println!("PROBE_HIT|{}|{}|{}|{}|tick={} kind={} source={} raw={}+{}w mitigated={}+{}w hp={}->{}",
            scenario.label,seed,target,moving,e.tick,e.kind,e.source_script,e.requested,e.requested_wound,e.mitigated,e.mitigated_wound,e.hp_before,e.hp_after);
    }
}

fn probe_seeds()->Vec<i32> {
    if let Ok(value)=std::env::var("SOULFU_BALANCE_SEEDS") {
        let seeds:Vec<i32>=value.split(',').map(|x|x.trim().parse().expect("integer combat probe seed")).collect();
        assert!(!seeds.is_empty());
        seeds
    } else {vec![5,17,29]}
}

fn selected(s:Scenario,target:&str,moving:bool)->bool {
    let contains=|key:&str,value:&str| std::env::var(key).ok().is_none_or(|filter| {
        value.to_ascii_lowercase().contains(&filter.to_ascii_lowercase())
    });
    contains("SOULFU_BALANCE_CASE",s.label) && contains("SOULFU_BALANCE_TARGET",target)
        && std::env::var("SOULFU_BALANCE_MOVING").ok().is_none_or(|v| {
            match v.as_str() {"1"=>moving,"0"=>!moving,_=>panic!("SOULFU_BALANCE_MOVING must be 0 or 1")}
        })
}

fn weapon_trial(room:&mut TestRoom,s:Scenario,target:&str,moving:bool,seed:i32) {
    if !selected(s,target,moving) {return;}
    let (h,foe,initial)=setup(room,s,target,moving,seed);
    let start=room.engine.main_game_frame;
    let mut previous=room.place(foe);
    let mut distance=0.0;
    let mut accepted=0;
    let mut arrows_spent=0u16;
    let mut prior_arrows=initial.arrows;
    for _ in 0..600 {
        if !live(room,h)||!live(room,foe){break;}
        if try_weapon(room,h,foe,s) {accepted+=1;}
        room.run(1);
        // A death/drop is not fired ammunition; count inventory consumption
        // only while the original hero is still alive.
        if live(room,h) {
            let remaining=arrows(room,h);
            arrows_spent+=prior_arrows.saturating_sub(remaining);
            prior_arrows=remaining;
        }
        if room.is_alive(foe) {
            let p=room.place(foe);
            distance+=(p[X]-previous[X]).hypot(p[Y]-previous[Y]);previous=p;
        }
    }
    let elapsed=room.engine.main_game_frame-start;
    summary(room,s,target,moving,seed,h,foe,initial,elapsed,accepted,0,arrows_spent,distance);
}

fn spell_trial(room:&mut TestRoom,s:Scenario,target:&str,moving:bool,seed:i32) {
    if !selected(s,target,moving) {return;}
    let (h,foe,initial)=setup(room,s,target,moving,seed);
    let start=room.engine.main_game_frame;
    let accepted=u32::from(try_spell(room,h,foe,s.item));
    let net=initial.mana.saturating_sub(room.mem[h.mana()]);
    // The full native Firestorm and Blizzard fields outlast ordinary attacks.
    let limit=match s.item {250|371=>420,370=>240,244=>180,_=>120};
    let mut previous=room.place(foe);
    let mut distance=0.0;
    for _ in 0..limit {
        if !live(room,h)||!live(room,foe){break;}
        room.run(1);
        if room.is_alive(foe) {
            let p=room.place(foe);
            distance+=(p[X]-previous[X]).hypot(p[Y]-previous[Y]);previous=p;
        }
    }
    // Legal L8 mana pool can genuinely reject an expensive Tier V page.
    // Report rejected casts rather than refilling the resource; no fake hits.
    if accepted==0 {println!("PROBE_REJECT|{}|{}|initial_mana={}",s.label,seed,initial.mana);}
    let elapsed=room.engine.main_game_frame-start;
    summary(room,s,target,moving,seed,h,foe,initial,elapsed,accepted,net,0,distance);
}

fn header() {
    println!("PROBE_HEADER|case|seed|target|moving|level|item|hp_mana_str_dex_int|defenses|target_hp0|target_hp1|hero_hp0|hero_hp1|ticks|accepted|direct_positive_events|burn_events|zero_damage_contacts|logged_hp_loss|mana0|net_mana_spent|mana1|arrows_spent|target_path_ft|effective_DPS|direct_events_per_accepted_action|arrow_contact_percent|HP_per_net_mana|result");
}

#[test]
#[ignore = "opt-in CPU balance measurements; use --ignored --nocapture, no GPU"]
fn combat_balance_probe_elf_and_melee_native() {
    header();
    let mut room=TestRoom::new();
    let early=[
        Scenario{label:"L1_Soldier_short",class:SOLDIER,level:1,item:SHORT,hand:1,ranged:false},
        Scenario{label:"L1_Elf_magic_bow",class:ELF,level:1,item:BOW_MAGIC,hand:0,ranged:true},
    ];
    let late=[
        Scenario{label:"L8_Soldier_dragon",class:SOLDIER,level:8,item:DRAGON,hand:1,ranged:false},
        Scenario{label:"L8_Dwarf_war_hammer",class:DWARF,level:8,item:224,hand:1,ranged:false},
        Scenario{label:"L8_Elf_longbow",class:ELF,level:8,item:LONGBOW,hand:0,ranged:true},
        Scenario{label:"L8_Elf_wildwood",class:ELF,level:8,item:WILDWOOD,hand:0,ranged:true},
    ];
    // Common seeds and same naturally spawned species across competing builds.
    let seeds=probe_seeds();
    let control_seed=seeds[0];
    for seed in seeds {
        for s in early {weapon_trial(&mut room,s,"CPORC",true,seed);}
        for s in late {
            weapon_trial(&mut room,s,"CPORC",true,seed);
            weapon_trial(&mut room,s,"CSOVJAG",true,seed);
            if seed==control_seed {weapon_trial(&mut room,s,"CSOVJAG",false,seed);}
        }
    }
}

#[test]
#[ignore = "opt-in native CPU spell measurements; use --ignored --nocapture, no GPU"]
fn combat_balance_probe_wizard_spell_native() {
    header();
    let mut room=TestRoom::new();
    let early=Scenario{label:"L1_Wizard_missile",class:WIZARD,level:1,item:232,hand:0,ranged:true};
    let late=[
        ("L8_Wizard_fireball",244),("L8_Wizard_firestorm",250),("L8_Wizard_meteor",370),
        ("L8_Wizard_blizzard",371),("L8_Wizard_chain",372),("L8_Wizard_singularity",373),("L8_Wizard_judgment",375),
    ];
    let seeds=probe_seeds();
    let control_seed=seeds[0];
    for seed in seeds {
        spell_trial(&mut room,early,"CPORC",true,seed);
        for (label,item) in late {
            let s=Scenario{label,class:WIZARD,level:8,item,hand:0,ranged:true};
            spell_trial(&mut room,s,"CSOVJAG",true,seed);
            if seed==control_seed {
                spell_trial(&mut room,s,"CSOVJAG",false,seed);
                spell_trial(&mut room,s,"CPORC",true,seed);
            }
        }
    }
}
// A single native cast against a genuinely pursuing pack, then no further
// actions. Compare damage, breadth, survivability, mana and enemy pursuit
// over one common 420-frame horizon (or until one side dies).
fn crowd_spell_trial(room:&mut TestRoom,s:Scenario,target:&str,seed:i32,count:usize,cast:bool) {
    if !selected(s,target,true) {return;}
    let (h,center,initial)=setup(room,s,target,true,seed);
    let mut foes=vec![center];
    for offset in [[-4.0,2.0],[4.0,2.0],[-7.0,4.0],[7.0,4.0]].into_iter().take(count-1) {
        let foe=room.spawn(target,offset,TEAM_MONSTER,0);
        room.mem.set(foe.spin(),49152);
        foes.push(foe);
    }
    // Choose the common, real middle target for targeted spells. All five
    // enemies are independent native actors, never a fabricated AoE dummy.
    room.run(1);
    let hp0:Vec<u8>=foes.iter().map(|&f|hp(room,f)).collect();
    assert_eq!(hp0.len(),count);
    assert!(hp0.iter().all(|&v|v>0 && v<255));
    let hero0=hp(room,h);
    let mana0=room.mem[h.mana()];
    room.damage.balance_probe=Some(Vec::new());
    let start=room.engine.main_game_frame;
    let accepted=cast && try_spell(room,h,center,s.item);
    let net=mana0.saturating_sub(room.mem[h.mana()]);
    let mut path=vec![0.0f32;count];
    let mut previous:Vec<[f32;2]>=foes.iter().map(|&f|room.place(f)).collect();
    let mut foe_live_ticks=0u32;
    let mut near_ticks=0u32;
    let mut nearest=vec![f32::INFINITY;count];
    let mut first_near=vec![None;count];
    while room.engine.main_game_frame-start<420 && live(room,h) && foes.iter().any(|&f|live(room,f)) {
        room.run(1);
        let elapsed=room.engine.main_game_frame-start;
        let hero=room.place(h);
        for (idx,&f) in foes.iter().enumerate() {
            if live(room,f) {
                foe_live_ticks+=1;
                let pos=room.place(f);
                let range=(pos[X]-hero[X]).hypot(pos[Y]-hero[Y]);
                path[idx]+=(pos[X]-previous[idx][X]).hypot(pos[Y]-previous[idx][Y]);
                previous[idx]=pos;
                nearest[idx]=nearest[idx].min(range);
                // A common proximity proxy, not a claim that a hit occurred.
                if range<5.0 {
                    near_ticks+=1;
                    first_near[idx].get_or_insert(elapsed);
                }
            }
        }
    }
    let hp1:Vec<u8>=foes.iter().map(|&f|hp(room,f)).collect();
    let lost:Vec<u8>=hp0.iter().zip(&hp1).map(|(&a,&b)|a.saturating_sub(b)).collect();
    let total:u32=lost.iter().map(|&v|u32::from(v)).sum();
    let dead=hp1.iter().filter(|&&v|v==0).count();
    let distinct=lost.iter().filter(|&&v|v>0).count();
    let elapsed=room.engine.main_game_frame-start;
    let trace=room.damage.balance_probe.take().unwrap();
    let hit_events:Vec<_>=trace.iter().filter(|e|e.attacker==h.number() && foes.iter().any(|f|f.number()==e.victim)
        && e.hp_before>e.hp_after).collect();
    let logged:u32=hit_events.iter().map(|e|u32::from(e.hp_before-e.hp_after)).sum();
    let burn=room.file("PBURNING",SDF_FILE_IS_RUN);
    let secondary=hit_events.iter().filter(|e|e.source_script==burn).count();
    let positive=hit_events.len()-secondary;
    let hero1=hp(room,h);
    let mana1=if room.is_alive(h){room.mem[h.mana()]}else{0};
    let efficiency=if net>0 {total as f32/f32::from(net)}else{0.0};
    let near_fraction=if foe_live_ticks>0 {near_ticks as f32/foe_live_ticks as f32}else{0.0};
    let path_total:f32=path.iter().sum();
    let rate=if foe_live_ticks>0 {path_total*60.0/foe_live_ticks as f32}else{0.0};
    let result=if dead==count {"pack_defeated"} else if hero1==0 {"hero_defeated"} else {"censored"};
    println!("CROWD|{}",vec![
        s.label.to_string(),seed.to_string(),target.to_string(),count.to_string(),cast.to_string(),
        format!("{:?}",initial.stats),accepted.to_string(),elapsed.to_string(),
        format!("{hp0:?}"),format!("{hp1:?}"),format!("{lost:?}"),total.to_string(),
        distinct.to_string(),dead.to_string(),positive.to_string(),secondary.to_string(),logged.to_string(),
        hero0.to_string(),hero1.to_string(),mana0.to_string(),net.to_string(),mana1.to_string(),
        format!("{efficiency:.2}"),foe_live_ticks.to_string(),near_ticks.to_string(),format!("{near_fraction:.3}"),
        format!("{rate:.2}"),format!("{first_near:?}"),format!("{nearest:?}"),result.to_string(),
    ].join("|"));
    for (idx,&f) in foes.iter().enumerate() {
        let direct=hit_events.iter().filter(|e|e.victim==f.number() && e.source_script!=burn).count();
        let burning=hit_events.iter().filter(|e|e.victim==f.number() && e.source_script==burn).count();
        println!("CROWD_ACTOR|{}|{}|{}|count={}|index={}|hp={}->{}|direct={}|burn={}|path={:.2}|firstnear={:?}",
            s.label,seed,target,count,idx,hp0[idx],hp1[idx],direct,burning,path[idx],first_near[idx]);
    }
}

#[test]
#[ignore = "opt-in native spell vs live crowd measurements; no GPU"]
fn combat_balance_probe_wizard_crowd_native() {
    println!("CROWD_HEADER|case|seed|target|count|cast|hp_mana_str_dex_int|accepted|ticks|pack_hp0|pack_hp1|pack_hplost|hp_lost_total|distinct_damaged|kills|direct_positive_events|burn_events|logged_hp_loss|hero_hp0|hero_hp1|mana0|net_mana_spent|mana1|HP_per_net_mana|foe_live_ticks|near_ticks|near_fraction|mean_live_foe_ft_per_sec|first_near_ticks|nearest_ft|result");
    let mut room=TestRoom::new();
    let spells=[
        ("L8_Wizard_fireball",244),("L8_Wizard_firestorm",250),("L8_Wizard_meteor",370),
        ("L8_Wizard_blizzard",371),("L8_Wizard_chain",372),("L8_Wizard_singularity",373),
        ("L8_Wizard_judgment",375),
    ];
    for seed in probe_seeds() {
        for target in ["CPORC","CWTPLATE"] {
            for count in [3usize,5] {
                if std::env::var("SOULFU_BALANCE_CROWD").ok().is_some_and(|v|v.parse::<usize>().expect("crowd must be 3 or 5")!=count) {
                    continue;
                }
                let control=Scenario{label:"L8_Wizard_no_cast",class:WIZARD,level:8,item:244,hand:0,ranged:true};
                crowd_spell_trial(&mut room,control,target,seed,count,false);
                for (label,item) in spells {
                    let s=Scenario{label,class:WIZARD,level:8,item,hand:0,ranged:true};
                    crowd_spell_trial(&mut room,s,target,seed,count,true);
                }
            }
        }
    }
}

/// Identical legal level/attribute budgets and genuine 1/2p boss HP scaling.
/// Both heroes act normally, no artificial damage/healing/mana/target HP,
/// and the path policy is the same as above (stationary ranged aim).
/// Compare sustained finite-ammo Elf with repeated native Wizard casts.
#[test]
#[ignore = "opt-in native solo/duo ranged boss balance, no GPU"]
fn combat_balance_probe_party_archer_vs_wizard() {
    let cases = [
        Scenario {label:"L8_Elf_longbow",class:ELF,level:8,item:LONGBOW,hand:0,ranged:true},
        Scenario {label:"L8_Elf_wildwood",class:ELF,level:8,item:WILDWOOD,hand:0,ranged:true},
        Scenario {label:"L8_Wizard_fireball",class:WIZARD,level:8,item:244,hand:0,ranged:true},
        Scenario {label:"L8_Wizard_firestorm",class:WIZARD,level:8,item:250,hand:0,ranged:true},
        Scenario {label:"L8_Wizard_meteor",class:WIZARD,level:8,item:370,hand:0,ranged:true},
        Scenario {label:"L8_Wizard_blizzard",class:WIZARD,level:8,item:371,hand:0,ranged:true},
    ];
    let mut room=TestRoom::new();
    for seed in probe_seeds() {
        for s in cases {
            if !selected(s,"CSOVJAG",true) { continue; }
            for count in [1usize,2] {
                room.damage.balance_probe=None;
                room.obj_setup();
                room.sound.stop_sounds();
                room.engine.main_game_frame=0;
                room.engine.main_video_frame=seed as u32;
                assert!(room.random_setup(seed));
                room.set_water(WATER_TYPE_WATER,-50.);
                room.input.player_device_type=[PLAYER_DEVICE_KEYBOARD,0,0,0];
                for i in 0..4 { room.mem.set_u16(LOCAL_PLAYER_CHARACTER+i*2,MAX_CHARACTER); }
                let mut heroes=Vec::new();
                for i in 0..count {
                    let start=[if count==1 {0.} else {i as f32*4.-2.},-12.];
                    let h=room.spawn_player(start,s.class);
                    room.mem[h.level()]=1;
                    room.mem[h.stat_points()]=0;
                    room.mem.set(h.experience(),0);
                    configure(&mut room,h,s);
                    room.mem.set(h.ai_timer(),0);
                    room.mem.set(h.goto(),start);
                    room.mem.set(h.spin(),16384);
                    heroes.push(h);
                }
                for (i,h) in heroes.iter().enumerate() {
                    room.mem.set_u16(LOCAL_PLAYER_CHARACTER+i as u32*2,h.number());
                    room.input.player_device_type[i]=if i==0 {PLAYER_DEVICE_KEYBOARD} else {PLAYER_DEVICE_JOYSTICK_1};
                }
                let foe=room.spawn("CSOVJAG",[0.,0.],TEAM_MONSTER,0);
                room.mem.set(foe.spin(),49152);
                room.run(2);
                let initial=hp(&room,foe);
                assert_eq!(initial,if count==1 {52} else {78},"native boss party HP");
                let initial_resource:Vec<_>=heroes.iter().map(|&h|if s.class==ELF {arrows(&room,h)} else {u16::from(room.mem[h.mana()])}).collect();
                let mut accepted=vec![0u32;count];
                let start=room.engine.main_game_frame;
                while room.engine.main_game_frame-start<600
                    && live(&room,foe) && heroes.iter().any(|&h|live(&room,h)) {
                    for (i,&h) in heroes.iter().enumerate() {
                        if !live(&room,h) || !live(&room,foe) { continue; }
                        let did=if s.class==ELF { try_weapon(&mut room,h,foe,s) }
                        else {
                            let (_,facing)=face(&mut room,h,foe);
                            facing && ready(&room,h,0) && room.mem.get(h.reload_left_timer())==0
                                && try_spell(&mut room,h,foe,s.item)
                        };
                        if did { accepted[i]+=1; }
                    }
                    room.run(1);
                }
                let ticks=room.engine.main_game_frame-start;
                let remaining=hp(&room,foe);
                let dps=f32::from(initial.saturating_sub(remaining))*60./ticks.max(1) as f32;
                let hero_hp:Vec<_>=heroes.iter().map(|&h|hp(&room,h)).collect();
                let hero_stats:Vec<_>=heroes.iter().map(|&h|stats(&room,h)).collect();
                let resource:Vec<_>=heroes.iter().map(|&h|if s.class==ELF {arrows(&room,h)} else {u16::from(room.mem[h.mana()])}).collect();
                println!("PARTY_RANGED|{}|seed={seed}|players={count}|stats={hero_stats:?}|boss={initial}->{remaining}|ticks={ticks}|actions={accepted:?}|hero_HP={hero_hp:?}|initial_resource={initial_resource:?}|remaining_resource={resource:?}|DPS={dps:.2}",s.label);
            }
        }
    }
}
