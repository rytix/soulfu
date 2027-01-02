// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

use crate::prelude::*;

pub struct EngineState {
    pub language_file: [Ptr; 16],
    pub quitgame: u8,
    /// Should update at a rate of GAME_FRAMES_PER_SECOND (but only when game is running...)
    pub main_game_frame: u32,
    /// Number of times the screen has been drawn...
    pub main_video_frame: u32,
    /// Should update at a rate of GAME_FRAMES_PER_SECOND (even when game isn't active...)
    pub main_video_frame_skipped: u32,
    /// TRUE if the local machine has joined or started a game
    pub main_game_active: bool,
    /// TRUE if the local players are actually playing (ie characters are spawned and runnin' around)
    pub play_game_active: bool,
    /// = 0;
    pub user_language: u8,
    /// = 0;
    pub user_language_phrases: i32,
    /// = FALSE;
    pub debug_active: u8,
    /// = FALSE;
    pub global_button_handled: bool,
    /// TRUE if game simulation is paused (F9 or escape menu)
    pub pause_active: u8,
    /// Number of game frames in last update...
    pub main_frame_skip: u16,
}

impl Default for EngineState {
    fn default() -> Self {
        Self {
            language_file: [NULL; 16],
            quitgame: 0,
            main_game_frame: 0,
            main_video_frame: 0,
            main_video_frame_skipped: 0,
            main_game_active: false,
            play_game_active: false,
            user_language: 0,
            user_language_phrases: 0,
            debug_active: 0,
            global_button_handled: false,
            pause_active: 0,
            main_frame_skip: 0,
        }
    }
}

impl Game {
    /// Draws the room and what's in it, from where the camera is.
    pub fn draw_world(&mut self) {
        self.capture_cursor_projection();
        // Skyboxcode by MiR 2008
        if !self.room.desert_backdrop
            && self.mem[MAP_ROOM_DATA + self.map.map_current_room as u32 * 40 + 13] & MAP_ROOM_FLAG_OUTSIDE != 0
        {
            display_texture_on();
            self.skybox_draw();
        }
        // End skybox code
        // Draw the world scene...
        self.display.drawing_world = true;
        self.room_draw(self.common.roombuffer);
        if self.room.desert_contact_shadows {
            self.character_shadow_draw_all();
        } else if self.display.volumetric_shadows_on
            && self.room.forest.as_ref().is_some_and(|f| f.uses_contact_shadows())
        {
            // Dense forest rooms use grounded contact shadows rather than creating volume geometry every frame.
            self.character_shadow_draw_all();
            self.forest_draw_tree_shadows();
        } else if self.display.volumetric_shadows_on && self.room.uses_dense_city_shadows() {
            // Retain rounded, grounded native shadows in dense city meshes.
            self.character_shadow_draw_all();
        } else if self.display.volumetric_shadows_on {
            self.volume_shadow_draw_all();
            if self.room.desert_backdrop {
                self.character_shadow_draw_desert_items();
            }
            if self.uses_resident_forest() {
                self.character_shadow_draw_all();
            }
        } else {
            self.character_shadow_draw_all();
        }
        // The desert backdrop is far beyond the playable scenery. Draw it after
        // the stencil-shadow overlay so a volume cannot darken the skybox.
        // Depth testing still protects every nearer opaque room surface.
        if self.room.desert_backdrop {
            display_blend_off();
            display_shade_off();
            display_texture_on();
            display_zbuffer_on();
            display_zbuffer_write_off();
            display_cull_on();
            self.skybox_draw();
            display_zbuffer_write_on();
        }
        let talk = self.talk_overlay_particles();
        self.character_draw_all_prime();
        self.character_draw_all(false, false);
        if self.room.room_water_type == WATER_TYPE_WATER {
            self.particle_draw_below_water(&talk);
        }
        self.water_draw_room(self.common.roombuffer);
        self.character_draw_all(true, false);
        if self.room.room_water_type == WATER_TYPE_WATER {
            self.particle_draw_above_water(&talk);
        } else {
            self.particle_draw_below_water(&talk);
            self.particle_draw_above_water(&talk);
        }
        self.character_draw_all(false, true);
        self.draw_tamed_markers();
        self.particle_draw_talk_overlay(&talk);
        self.draw_npc_speech();
    }

    fn network_draw_guest(&mut self) {
        self.mem.slice_mut(COLOR_TEMP,3).copy_from_slice(&[0,0,0]);
        self.display_clear_buffers();
        // Pilot guest is slot 1. Lobby will set the assigned slot explicitly.
        let Some(target)=self.network_guest_begin_visual(1) else{self.network_draw_guest_hud();return;};
        let Some(camera)=self.network_guest_camera(target)else{self.network_guest_end_visual();return;};
        self.character_bone_frame_all();
        self.display.onscreen_draw_count=0;
        self.display_look_from(&camera);
        self.display.map_side_xy=[self.display.camera_side_xyz[0],self.display.camera_side_xyz[1]];self.capture_cursor_projection();
        display_texture_off();display_blend_off();display_shade_off();display_zbuffer_on();display_cull_on();
        self.draw_world();
        self.network_guest_end_visual();self.network_draw_guest_hud();self.network_draw_guest_ability();self.network_draw_guest_bag();
    }

    // Read only locally compiled language labels and authenticated host stats.
    pub(crate) fn network_guest_label(&mut self,row:i32)->Ptr{
        let Some(place)=crate::script::compiler::function_place(self,b"WCOOP",b"HUDLABEL")else{return BAD_STRING;};
        let index=self.sdf_find_filetype("WCOOP",SDF_FILE_IS_RUN);
        if index==NULL{return BAD_STRING;}
        let run=self.sdf_index_get_data(index);
        let old=self.script.current_object_data;
        let stack=self.mem.enter();let arg=self.mem.alloca(4);self.mem.set_i32(arg,row);
        self.script.current_object_data=NULL;
        let int=self.run_script(run+u32::from(place),run,1,arg,0,NULL);
        let label=if int{self.script.return_int as Ptr}else{BAD_STRING};
        self.script.current_object_data=old;self.mem.leave(stack);
        label
    }

    // Read-only rendering of the same atlas regions used by WSTATUS.
    // No native status window script, inventory mutation or local simulation.
    fn guest_hud_region(&self,tex:u32,[x,y,w,h]:[f32;4],[px,py,pw,ph]:[f32;4]){
        if tex==0||w<=0.||h<=0.||pw<=1.||ph<=1.{return;}
        display_texture_on();display_blend_off();display_pick_texture(tex);self.display_color(WHITE);
        let [l,t,r,b]=[(px+0.5)/512.,(py+0.5)/512.,(px+pw-0.5)/512.,(py+ph-0.5)/512.];
        display_start_fan();
        for ([sx,sy],[u,v]) in [([x,y],[l,t]),([x+w,y],[r,t]),([x+w,y+h],[r,b]),([x,y+h],[l,b])]{
            display_texpos_xy(u,v);display_vertex_xy(sx,sy);
        }
        display_end();
    }
    fn guest_hud_panel(&mut self,tex:u32,[x,y,w,h]:[f32;4]){
        if tex==0{display_texture_off();display_blend_trans();self.display_rectangle([16,6,4,220],[x,y,x+w,y+h]);return;}
        let cap=7.2_f32.min(w*0.44).min(h*0.44);
        let xw=[(x,cap,4.,36.),(x+cap,w-2.*cap,40.,42.),(x+w-cap,cap,82.,36.)];
        let yh=[(y,cap,4.,36.),(y+cap,h-2.*cap,40.,42.),(y+h-cap,cap,82.,36.)];
        for (xx,ww,px,pw) in xw{for (yy,hh,py,ph) in yh{self.guest_hud_region(tex,[xx,yy,ww,hh],[px,py,pw,ph]);}}
    }

    fn network_draw_guest_hud(&mut self){
        self.gl_load_matrix(WINDOW_CAMERA_MATRIX);
        display_zbuffer_off();display_cull_off();display_texture_off();display_blend_trans();
        let stats=self.network_guest_stats(1);
        let live=self.network_coop_menu_get(100)==6;
        if let Some(s)=stats{
            let index=self.sdf_find_filetype("=KUFIELD",SDF_FILE_IS_RGB);
            let tex=if index==NULL{0}else{self.mem.u32(self.sdf_index_get_data(index)+2)};
            let w=143.2;let h=if s.mana_max>0{34.}else{24.};let x=(self.display.virtual_x-w)*0.5;let y=298.-h;
            self.guest_hud_panel(tex,[x,y,w,h]);
            let name_len=s.name.iter().position(|&b|b==0).unwrap_or(15);
            if name_len>0{
                let name=std::str::from_utf8(&s.name[..name_len]).unwrap_or("");
                let width=(name.len()as f32*7.+14.).max(32.);
                let nx=(self.display.virtual_x-width)*0.5;
                self.guest_hud_panel(tex,[nx,y-11.,width,12.]);
                display_texture_on();display_blend_trans();display_pick_texture(self.display.texture_ascii);self.display_color(WHITE);
                self.display_string(name,nx+7.,y-10.,7.);
            }
            let (xp,goal)=crate::world::experience::hero_display_xp(s.level,s.xp);
            let rows=[(0,u16::from(s.hp),u16::from(s.hp_max),4.,171.,true),(1,u16::from(s.mana),u16::from(s.mana_max),122.,171.,s.mana_max>0),(2,xp,goal,4.,187.,true)];
            let mut row_y=y+3.;
            for (row,current,max,fillx,filly,show) in rows{
                if !show{continue;}
                let label=self.network_guest_label(row);
                let bx=x+54.;let bw=84.;let bh=8.8;
                if max>0{
                    self.guest_hud_region(tex,[bx,row_y,bw,bh],[4.,136.,235.,30.]);
                    let frac=(f32::from(current)/f32::from(max)).clamp(0.,1.);
                    if frac>0.{
                        self.guest_hud_region(tex,[bx+6.,row_y+2.4,72.*frac,4.],[fillx,filly,112.*frac,12.]);
                    }
                }
                display_texture_on();display_blend_trans();display_pick_texture(self.display.texture_ascii);self.display_color(WHITE);
                let scale=(48./self.mem.strlen(label).max(1)as f32).min(7.);
                self.display_string(label,x+6.,row_y+0.8,scale);
                let value=if max==0{current.to_string()}else{format!("{current}/{max}")};
                self.display_string(value.as_str(),bx+(bw-value.len()as f32*6.5)*0.5,row_y+1.,6.5);
                row_y+=10.;
            }
        }
        if !live||stats.is_none(){
            display_texture_on();display_pick_texture(self.display.texture_ascii);self.display_color(WHITE);
            let label=self.network_guest_label(if live{4}else{5});
            self.display_string(label,5.,49.,7.);
            self.display_string("ESC",5.,59.,7.);
        }
        display_texture_off();display_blend_off();display_cull_on();display_zbuffer_on();
    }

    pub fn main_loop(&mut self) {
        log!("INFO:   Starting main loop");
        display_zbuffer_on();
        display_cull_on();

        // Loop as long as escape isn't pressed
        self.engine.main_game_frame = 0;
        self.engine.main_video_frame = 0;
        self.engine.main_video_frame_skipped = 0;
        self.engine.quitgame = 0;
        // Controller setup already polled held buttons before the first frame.
        self.discard_startup_input();
        // Opt-in QA overlay: counts successful native window submissions, not
        // simulation ticks or estimated GPU throughput. Keep replays unchanged.
        let fps_enabled = std::env::var_os("SOULFU_SHOW_FPS").is_some() && !crate::playtest::active();
        let mut fps_start = std::time::Instant::now();
        let mut fps_count = 0u32;
        let mut fps_value: Option<f64> = None;
        let mut fps_playing = false;
        while self.engine.quitgame as i32 == 0 {
            self.main_timer_start(); // Game timer...

            // Guest mode can only draw received state. The ordinary input,
            // AI, collision, save-window and item script paths belong to the host.
            self.network_tick_host();
            self.network_tick_lobby();
            self.network_tick_coop_menu();
            if self.network_guest_readonly() {
                self.network_tick_guest();
                self.network_draw_guest();self.sound.update(&self.mem);
                if fps_enabled {
                    if !fps_playing {fps_start=std::time::Instant::now();fps_count=0;fps_value=None;fps_playing=true;}
                    let label=fps_value.map_or_else(||"FPS --".to_owned(),|v|format!("FPS {:3.0}",v));
                    self.gl_load_matrix(WINDOW_CAMERA_MATRIX);display_zbuffer_off();display_texture_on();display_blend_trans();
                    display_pick_texture(self.display.texture_ascii);self.display_color(WHITE);
                    self.display_string(label.as_str(),5.,5.,7.);
                    display_blend_off();display_zbuffer_on();
                }
                let presented=self.display_swap();
                if fps_enabled {
                    fps_count+=u32::from(presented);
                    let elapsed=fps_start.elapsed().as_secs_f64();
                    if elapsed>=1.0{fps_value=Some(f64::from(fps_count)/elapsed);fps_count=0;fps_start=std::time::Instant::now();}
                }
                self.input_reset_window_key_pressed();
                self.input_read();
                let bag_input=self.network_guest_bag_tick();
                if self.input.key_pressed[SCANCODE_ESCAPE]&&!bag_input{self.network_exit_guest();self.main_timer_end();continue;}
                if !bag_input{self.network_guest_camera_controls();}
                else {self.input.mouse_camera_active=false;}
                self.network_guest_consume_scroll(bag_input);
                self.network_sample_guest_input();
                self.input.mouse_pressed.fill(false);self.input.mouse_unpressed.fill(0);
                self.network_tick_guest();
                self.engine.main_video_frame+=1;
                self.common.main_timer_length=0;
                self.main_timer_end();
                continue;
            }

            // Draw the world, if we're actually playing the game...
            self.mem[COLOR_TEMP] = 0;
            self.mem[COLOR_TEMP + 1] = 0;
            self.mem[COLOR_TEMP + 2] = 0;
            if self.engine.play_game_active {
                if self.map.map_current_room < MAX_MAP_ROOM
                    && self.mem[MAP_ROOM_DATA + self.map.map_current_room as u32 * 40 + 13] & MAP_ROOM_FLAG_OUTSIDE != 0
                {
                    self.mem[COLOR_TEMP] = 64;
                    self.mem[COLOR_TEMP + 1] = 64;
                    self.mem[COLOR_TEMP + 2] = 255;
                }
                self.display_clear_buffers();
                self.split_update();

                if self.input.key_pressed[SCANCODE_F9] {
                    self.engine.pause_active = (self.engine.pause_active == 0) as u8;
                    self.mem[DEBUG_STRING] = 0;
                }
                // !!!BAD!!!
                // !!!BAD!!!
                // !!!BAD!!!
                // !!!BAD!!!
                // !!!BAD!!!
                // !!!BAD!!!
                // Move characters around...
                self.engine.main_frame_skip = 0;
                if self.common.main_timer_length >= 16 {
                    // Only do up to 4 updates per drawn frame to ensure that the game doesn' get totally
                    // hosed from being too slow to update (and constantly has more and more frames
                    // to catch up on...)
                    while self.common.main_timer_length >= 16 && self.engine.main_frame_skip < 4 {
                        self.character_local_player_control();
                        if self.engine.pause_active == 0 {
                            if self.script.global_luck_timer > 0 {
                                self.script.global_luck_timer -= 1;
                            }
                            self.character_update_all();
                            self.character_collide_all();
                            self.particle_update_all();
                            self.character_bone_frame_all();
                            self.character_refresh_items_all();
                            self.arena_training_update();
                        } else {
                            self.character_bone_frame_all();
                        }

                        self.common.main_timer_length -= 16;
                        self.engine.main_game_frame += 1;
                        self.network_publish_world_frame();
                        self.engine.main_frame_skip += 1;
                    }
                } else {
                    self.character_local_player_control();
                    self.character_bone_frame_all();
                }

                self.display.onscreen_draw_count = 0;

                // Figure out the camera position...
                self.display_camera_position(self.engine.main_frame_skip, 0.95, 0.99);

                // Rotate the camera...
                self.display_look_at(CAMERA_XYZ, TARGET_XYZ);
                // Remember camera facing for automap...  Use side, because fore can look down and
                // that screws up the scaling...
                self.display.map_side_xy[X] = self.display.camera_side_xyz[X];
                self.display.map_side_xy[Y] = self.display.camera_side_xyz[Y];

                if self.split.is_on() {
                    self.draw_views();
                } else {
                    self.draw_world();
                }
            // Draw axis arrows...
            } else {
                // Game isn't active, but still run our timers so the window scripts
                // work right...
                self.engine.pause_active = 0;
                self.split_update();
                self.display_clear_buffers();
                self.character_bone_frame_clear();
                self.engine.main_frame_skip = 0;
                while self.common.main_timer_length >= 16 {
                    self.engine.main_frame_skip += 1;
                    self.common.main_timer_length -= 16;
                }
            }
            self.engine.main_video_frame_skipped += self.engine.main_frame_skip as u32;

            // Draw window stuff...
            self.display.drawing_world = false;
            self.gl_load_matrix(WINDOW_CAMERA_MATRIX);
            display_zbuffer_off();
            display_texture_on();
            display_blend_trans();
            display_cull_on();

            if self.menu.has_backdrop && !self.engine.play_game_active {
                self.backdrop_draw();
            }
            self.encounter_draw();
            self.hints_draw();
            self.windows_update();

            // Handle funky enchantment targeting clicks...
            if self.script.enchant_cursor_active {
                // Constantly check for dead character...
                self.script.enchant_cursor_active = false;
                if self.script.enchant_cursor_character < MAX_CHARACTER
                    && self.object.main_character_on[self.script.enchant_cursor_character as usize] != 0
                    && self.mem[Character::nth(self.script.enchant_cursor_character as u32).hits()] > 0
                {
                    self.script.enchant_cursor_active = true;
                }
            }
            if self.input.mouse_draw != 0 && self.script.enchant_cursor_active {
                // Is player still alive?
                if self.input.mouse_pressed[BUTTON0] {
                    // Was it clicked on a character?
                    if self.input.mouse_current_object == NULL && self.input.mouse_current_item < MAX_CHARACTER {
                        // Figger out who the target is...
                        self.script.enchant_cursor_target = self.input.mouse_current_item;
                        self.script.enchant_cursor_target_item = 0; // Means character itself...
                        self.call_enchantment_function();
                        if self.script.return_int != 0 {
                            // Revert to normal cursor if EnchantUsage() returns TRUE
                            self.script.enchant_cursor_active = false;
                        }
                    }
                }
            }

            // Handle input changes...
            self.input_update();
            if DEVTOOL {
                self.render.selection_close_type = 0;
                if self.render.select_pick_on && self.input.mouse_down[BUTTON0] == 0 {
                    self.render.select_pick_on = false;
                }
                if self.render.select_move_on && self.input.mouse_down[BUTTON0] == 0 {
                    self.render.select_move_on = false;
                    self.render.selection_close_type = BORDER_MOVE;
                }
                if self.render.selection_box_on {
                    // It's on...
                    self.render_box();

                    // Close if button released
                    if self.input.mouse_down[BUTTON0] == 0 {
                        self.render.selection_box_on = false;
                        self.render.selection_close_type = BORDER_SELECT;
                        // Ensure that top left is less than bottom right...
                        if self.render.selection_box_tl[X] > self.render.selection_box_br[X] {
                            std::mem::swap(&mut self.render.selection_box_tl[X], &mut self.render.selection_box_br[X]);
                        }
                        if self.render.selection_box_tl[Y] > self.render.selection_box_br[Y] {
                            std::mem::swap(&mut self.render.selection_box_tl[Y], &mut self.render.selection_box_br[Y]);
                        }
                    }
                }
            }

            // Draw the cursor...
            display_pick_texture(self.display.texture_ascii);
            if self.input.mouse_idle_timer > 1800 && self.input.mouse_alpha > 0 {
                self.input.mouse_alpha -= 1;
            }
            if self.input.mouse_idle_timer < 30 && self.input.mouse_alpha < 255 {
                self.input.mouse_alpha += 1;
                self.input.mouse_alpha = ((self.input.mouse_alpha as i32
                    + self.input.mouse_alpha as i32
                    + self.input.mouse_alpha as i32
                    + 255)
                    >> 2) as u8;
            }
            self.mem[COLOR_TEMP] = 255;
            self.mem[COLOR_TEMP + 1] = 255;
            self.mem[COLOR_TEMP + 2] = 255;
            self.mem[COLOR_TEMP + 3] = self.input.mouse_alpha;
            self.display_color_alpha(COLOR_TEMP);
            if self.input.mouse_draw != 0 {
                let mut x = self.input.mouse_x;
                let mut y = self.input.mouse_y;

                // Draw the cursor
                if self.script.enchant_cursor_active {
                    self.display_string(CURSOR_TARGET, x - 7.5, y - 7.5, 15.0);
                } else {
                    if self.input.mouse_down[BUTTON0] != 0 {
                        // Draw a click cursor...
                        self.display_string(CURSOR_CLICK, x, y, 15.0);
                    } else {
                        // Draw a normal cursor...
                        self.display_string(CURSOR_NORMAL, x, y, 15.0);
                    }
                }

                // Draw the alternate text...
                if self.mem[MOUSE_TEXT] != 0 {
                    [x, y] = self.menu_text_place().unwrap_or([x + 12.0, y + 12.0]);
                    let alt_text = MOUSE_TEXT;
                    let mut brx = x + self.script.script_window_scale * (self.mem.strlen(alt_text) + 1) as f32;
                    let bry = y + self.script.script_window_scale * 1.2;
                    if brx > self.display.virtual_x {
                        x = self.display.virtual_x - (brx - x);
                        brx = self.display.virtual_x;
                    }
                    self.display_color_alpha(WHITER);
                    self.display_mouse_text_box(x, y, brx, bry, self.display.texture_winalt);
                    self.display_color(WHITE);
                    display_pick_texture(self.display.texture_ascii);
                    self.display_string(
                        alt_text,
                        x + self.script.script_window_scale * 0.5,
                        y + self.script.script_window_scale * 0.1,
                        self.script.script_window_scale,
                    );
                    if self.input.mouse_text_timer == 0 {
                        self.mem[MOUSE_TEXT] = 0;
                    }
                }
            }

            // Draw the debug string
            self.display_color(WHITE);
            if self.compiler.has_errors {
            } else {
                if DEVTOOL {
                    if self.input.key_down[SCANCODE_F11] {
                        self.mem.set_str(
                            DEBUG_STRING,
                            &format!("Obj == {}, Item == {}", self.input.mouse_last_object, self.input.mouse_last_item),
                        );
                    }
                    if self.engine.pause_active == 0 {
                        self.display_string(DEBUG_STRING, 0.0, 290.0, 10.0);
                    }
                }
            }
            if self.engine.pause_active != 0 && self.engine.play_game_active {
                self.main_draw_paused();
            }

            // Do fade out effect...
            display_texture_off();
            display_blend_off();
            display_shade_on();
            self.display_fade();
            display_shade_off();
            display_zbuffer_on();
            // Display a single FPS counter above the world and split-screen UI.
            // Display only during gameplay and keep it out of replay goldens.
            if fps_enabled && self.engine.play_game_active {
                if !fps_playing {
                    fps_start = std::time::Instant::now();
                    fps_count = 0;
                    fps_value = None;
                    fps_playing = true;
                }
                let label = fps_value.map_or_else(|| "FPS --".to_owned(), |v| format!("FPS {:3.0}", v));
                self.gl_load_matrix(WINDOW_CAMERA_MATRIX);
                display_zbuffer_off();
                display_texture_on();
                display_blend_trans();
                display_pick_texture(self.display.texture_ascii);
                self.display_color(BLACK);
                self.display_string(label.as_str(), 4.65, 3.65, 6.0);
                self.display_color(WHITE);
                self.display_string(label.as_str(), 4.0, 3.0, 6.0);
                display_texture_off();
                display_blend_off();
                display_zbuffer_on();
            } else {
                fps_playing = false;
            }
            // Display everything once it's drawn...
            let presented = self.display_swap();
            if fps_enabled && fps_playing {
                fps_count += u32::from(presented);
                let elapsed = fps_start.elapsed().as_secs_f64();
                if elapsed >= 1.0 {
                    let measured = f64::from(fps_count) / elapsed;
                    fps_value = Some(measured);
                    log!("INFO:   Live FPS {:.1}", measured);
                    fps_count = 0;
                    fps_start = std::time::Instant::now();
                }
            }

            // Reset our input...  Do once per display
            self.input_reset_window_key_pressed();
            self.input_read();
            if self.engine.main_video_frame == 0 {
                self.discard_startup_input();
            }
            self.sound.update(&self.mem);
            // !!!BAD!!!
            // !!!BAD!!!
            // !!!BAD!!!
            // !!!BAD!!!
            // !!!BAD!!!
            // !!!BAD!!!
            // Handle camera controls...
            self.input_camera_controls();

            self.engine.main_video_frame += 1;
            if DEVTOOL && self.input.key_pressed[SCANCODE_F10] {
                self.engine.debug_active = (self.engine.debug_active + 1) & 1;
            }
            self.main_timer_end();
        }
    }
}

// ---- what the scripts ask for

impl Game {
    /// Lets the local players play.
    pub fn start_game(&mut self) {
        if !self.engine.play_game_active {
            self.bind_solo_start_pad();
        }
        self.engine.play_game_active = true;
        log!("INFO:   Starting game");
        for player in 0..MAX_LOCAL_PLAYER as usize {
            for button in 0..4 {
                self.input.player_device_button_pressed[player][button] = false;
                self.input.player_device_button_unpressed[player][button] = false;
            }
        }
    }

    /// Changes the language of the game.  Without its file it's the first one.
    pub fn set_language(&mut self, language: i32) {
        if language < LANGUAGE_MAX {
            self.engine.user_language = language as u8;
        }
        if self.engine.language_file[self.engine.user_language as usize] == NULL {
            self.engine.user_language = 0;
        }
        let file = self.engine.language_file[self.engine.user_language as usize];
        self.engine.user_language_phrases = if file != NULL { self.sdf_read_unsigned_int(file) as i32 } else { 0 };
    }

    /// Gives a string from the current .LAN file...  Multilingual support...
    pub fn language_text(&self, number: i32) -> Ptr {
        if number > 0 && number <= self.engine.user_language_phrases {
            let file = self.engine.language_file[self.engine.user_language as usize];
            file + (self.sdf_read_unsigned_int(file + number as u32 * 4) & 0x00FFFFFF)
        } else {
            BAD_STRING
        }
    }
}
