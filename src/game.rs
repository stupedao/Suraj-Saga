use std::collections::HashSet;
use std::f32::consts::{PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles, Vec4};
use winit::event::{ElementState, MouseButton};
use winit::keyboard::KeyCode;

use crate::engine::audio::{AudioEngine, MusicMood, SfxKind};
use crate::engine::mesh::{
    build_ocean_mesh, build_terrain_mesh, GpuMesh, HairStyle, MaterialId, MeshKind,
};
use crate::engine::renderer::{Camera, Environment, Light, Particle, RenderScene, SceneItem};
use crate::engine::text_ui::{FontFace, UiSystem};
use crate::story::{self, Chapter, DialogueLine};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Title,
    Controls,
    Playing,
    Paused,
    GameOver,
    Ending,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoryAction {
    StartRaidCombat,
    SpawnRaidBoss,
    StartTenWinters,
    SpawnWinterWave(usize),
    StartBoatBuilding,
    StartVoyage,
    StartGanjaLand,
    StartFamilyEnding,
    CompleteSaga,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InteractTarget {
    Npc(usize),
    Timber(usize),
    Plot(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NpcKind {
    Rohit,
    Shlok,
    Raj,
    Sangitha,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EnemyKind {
    Raider,
    Berserker,
    Vardhan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyState {
    Idle,
    Chase,
    Windup,
    Recover,
    Stagger,
    Dead,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CropStage {
    Unworked,
    Tilled,
    Planted,
    Growing,
    Ready,
}

#[derive(Clone)]
pub struct Player {
    pub pos: Vec3,
    pub yaw: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub stamina: f32,
    pub max_stamina: f32,
    pub attack_timer: f32,
    pub attack_hit_done: bool,
    pub dodge_timer: f32,
    pub dodge_cooldown: f32,
    pub invuln: f32,
    pub flash: f32,
    pub walk_anim: f32,
    pub is_child: bool,
    pub damage_cooldown: f32,
}

#[derive(Clone)]
pub struct Enemy {
    pub kind: EnemyKind,
    pub pos: Vec3,
    pub yaw: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub state: EnemyState,
    pub timer: f32,
    pub attack_hit_done: bool,
    pub flash: f32,
    pub dead_timer: f32,
    pub walk_anim: f32,
}

#[derive(Clone)]
pub struct Npc {
    pub kind: NpcKind,
    pub pos: Vec3,
    pub yaw: f32,
    pub walk_anim: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Prop {

    pub kind: MeshKind,
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: f32,
    pub tint: Vec4,
    pub collision_radius: f32,
    pub interactable: bool,
    pub active: bool,
    pub timber: bool,
}

#[derive(Clone)]
pub struct Plot {
    pub pos: Vec3,
    pub stage: CropStage,
    pub growth: f32,
}

#[derive(Clone)]
pub struct Obstacle {
    pub pos: Vec3,
    pub radius: f32,
    pub kind: MeshKind,
    pub yaw: f32,
    pub scale: f32,
}

#[derive(Clone, Copy, Debug)]
struct FxParticle {
    pos: Vec3,
    vel: Vec3,
    life: f32,
    max_life: f32,
    size: f32,
    color: Vec4,
    gravity: f32,
}

pub struct CameraRig {
    pub focus: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub current_pos: Vec3,
}

pub struct DialogueState {
    pub lines: Vec<DialogueLine>,
    pub index: usize,
    pub visible_chars: usize,
    pub timer: f32,
    pub on_complete: Option<StoryAction>,
}

#[derive(Default)]
struct Input {
    keys: HashSet<KeyCode>,
    pressed: HashSet<KeyCode>,
    mouse_delta: Vec2,
    attack_pressed: bool,
    interact_pressed: bool,
}

impl Input {
    fn set_key(&mut self, code: KeyCode, state: ElementState, repeat: bool) {
        match state {
            ElementState::Pressed => {
                if self.keys.insert(code) && !repeat {
                    self.pressed.insert(code);
                }
            }
            ElementState::Released => {
                self.keys.remove(&code);
            }
        }
    }

    fn set_mouse_button(&mut self, button: MouseButton, state: ElementState) {
        if button == MouseButton::Left && state == ElementState::Pressed {
            self.attack_pressed = true;
        }
    }

    fn is_down(&self, code: KeyCode) -> bool {
        self.keys.contains(&code)
    }

    fn pressed_once(&self, code: KeyCode) -> bool {
        self.pressed.contains(&code)
    }

    fn consume_action_keys(&mut self) {
        self.pressed.clear();
        self.mouse_delta = Vec2::ZERO;
        self.attack_pressed = false;
        self.interact_pressed = false;
    }
}

pub struct Game {
    pub gl: std::sync::Arc<glow::Context>,
    pub mode: Mode,
    pub chapter: Chapter,
    pub terrain: Option<GpuMesh>,
    pub ocean: Option<GpuMesh>,
    pub env: Environment,
    pub camera: CameraRig,
    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub npcs: Vec<Npc>,
    pub props: Vec<Prop>,
    pub plots: Vec<Plot>,
    pub obstacles: Vec<Obstacle>,
    pub particles: Vec<Particle>,
    pub lights: Vec<Light>,
    pub dialogue: Option<DialogueState>,
    pub objective: String,
    pub objective_progress: Option<(usize, usize)>,
    pub interact_prompt: Option<String>,
    pub interact_marker: Option<Vec3>,
    pub game_over_reason: String,
    pub title_index: usize,
    pub pause_index: usize,
    pub ending_free_roam: bool,
    pub muted: bool,
    pub damage_flash: f32,
    pub chapter_title_timer: f32,
    pub time: f32,
    pub chapter_time: f32,
    pub fade_in: f32,
    pub hit_stop: f32,
    pub trauma: f32,
    pub screen_w: f32,
    pub screen_h: f32,
    pub raid_stage: usize,
    pub winter_wave: usize,
    pub timber_collected: usize,
    pub harvest_count: usize,
    pub voyage_time: f32,
    pub voyage_day: u32,
    pub hull: f32,
    pub boat_yaw: f32,
    pub boat_speed: f32,
    pub family_spawned: bool,
    pub boss_defeated: bool,
    pub current_boss: Option<usize>,
    input: Input,
    fx_particles: Vec<FxParticle>,
    scene_items: Vec<SceneItem>,
    rng: Rng,
    next_voyage_dialog: u32,
    wave_delay: f32,
    interact_target: Option<InteractTarget>,
    return_mode: Option<Mode>,
}

impl Game {
    pub fn new(
        gl: std::sync::Arc<glow::Context>,
        width: u32,
        height: u32,
        preview_chapter: Option<Chapter>,
    ) -> Result<Self, String> {
        let ocean = unsafe { build_ocean_mesh(&gl, 300.0, 96)? };
        let mut game = Self {
            gl,
            mode: Mode::Title,
            chapter: Chapter::Childhood,
            terrain: None,
            ocean: Some(ocean),
            env: Environment::default(),
            camera: CameraRig {
                focus: Vec3::new(0.0, 1.2, 0.0),
                yaw: 0.4,
                pitch: 0.52,
                distance: 8.0,
                current_pos: Vec3::new(0.0, 4.0, 8.0),
            },
            player: Player {
                pos: Vec3::new(0.0, 0.0, 4.0),
                yaw: 0.0,
                hp: 100.0,
                max_hp: 100.0,
                stamina: 100.0,
                max_stamina: 100.0,
                attack_timer: 0.0,
                attack_hit_done: false,
                dodge_timer: 0.0,
                dodge_cooldown: 0.0,
                invuln: 0.0,
                flash: 0.0,
                walk_anim: 0.0,
                is_child: true,
                damage_cooldown: 0.0,
            },
            enemies: Vec::new(),
            npcs: Vec::new(),
            props: Vec::new(),
            plots: Vec::new(),
            obstacles: Vec::new(),
            particles: Vec::new(),
            lights: Vec::new(),
            dialogue: None,
            objective: String::new(),
            objective_progress: None,
            interact_prompt: None,
            interact_marker: None,
            game_over_reason: String::new(),
            title_index: 0,
            pause_index: 0,
            ending_free_roam: false,
            muted: false,
            damage_flash: 0.0,
            chapter_title_timer: 0.0,
            time: 0.0,
            chapter_time: 0.0,
            fade_in: 0.0,
            hit_stop: 0.0,
            trauma: 0.0,
            screen_w: width as f32,
            screen_h: height as f32,
            raid_stage: 0,
            winter_wave: 0,
            timber_collected: 0,
            harvest_count: 0,
            voyage_time: 0.0,
            voyage_day: 0,
            hull: 100.0,
            boat_yaw: 0.0,
            boat_speed: 5.0,
            family_spawned: false,
            boss_defeated: false,
            current_boss: None,
            input: Input::default(),
            fx_particles: Vec::new(),
            scene_items: Vec::new(),
            rng: Rng::new(0x4a4a_1337),
            next_voyage_dialog: 0,
            wave_delay: 0.0,
            interact_target: None,
            return_mode: None,
        };
        game.set_screen_size(width, height);
        if let Some(chapter) = preview_chapter {
            game.start_preview(chapter);
        } else {
            game.set_chapter(Chapter::Childhood);
        }
        Ok(game)
    }

    pub fn set_screen_size(&mut self, width: u32, height: u32) {
        self.screen_w = width.max(1) as f32;
        self.screen_h = height.max(1) as f32;
    }

    pub fn set_key(&mut self, code: KeyCode, state: ElementState, repeat: bool) {
        self.input.set_key(code, state, repeat);
    }

    pub fn set_mouse_button(&mut self, button: MouseButton, state: ElementState) {
        self.input.set_mouse_button(button, state);
    }

    pub fn add_mouse_delta(&mut self, delta: Vec2) {
        self.input.mouse_delta += delta;
    }

    pub fn request_quit(&mut self) {
        // Kept for symmetry with host input; actual exit is handled by the app.
    }

    pub fn should_capture_cursor(&self) -> bool {
        matches!(self.mode, Mode::Playing) && self.dialogue.is_none()
    }

    pub fn update(&mut self, dt: f32, audio: &mut AudioEngine) {
        let dt = dt.min(1.0 / 20.0);
        self.time += dt;
        self.chapter_time += dt;
        self.chapter_title_timer = (self.chapter_title_timer + dt).min(5.0);
        self.fade_in = (self.fade_in + dt * 1.6).min(1.0);
        self.damage_flash = (self.damage_flash - dt * 2.0).max(0.0);
        self.trauma = (self.trauma - dt * 1.8).max(0.0);

        if self.input.pressed_once(KeyCode::KeyM) {
            self.muted = !self.muted;
            audio.set_mix(0.75, 0.9, self.muted, false);
        }

        match self.mode {
            Mode::Title => self.update_title(dt, audio),
            Mode::Controls => self.update_controls(audio),
            Mode::Paused => self.update_paused(audio),
            Mode::GameOver => self.update_game_over(audio),
            Mode::Ending => self.update_ending(audio),
            Mode::Playing => self.update_playing(dt, audio),
        }

        self.update_particles(dt);
        self.input.consume_action_keys();
    }

    fn update_title(&mut self, _dt: f32, audio: &mut AudioEngine) {
        if self.input.pressed_once(KeyCode::ArrowUp) || self.input.pressed_once(KeyCode::KeyW) {
            self.title_index = (self.title_index + 2) % 3;
            audio.play_sfx(SfxKind::UiMove);
        }
        if self.input.pressed_once(KeyCode::ArrowDown) || self.input.pressed_once(KeyCode::KeyS) {
            self.title_index = (self.title_index + 1) % 3;
            audio.play_sfx(SfxKind::UiMove);
        }
        if self.input.pressed_once(KeyCode::Enter) || self.input.pressed_once(KeyCode::KeyE) {
            match self.title_index {
                0 => {
                    audio.play_sfx(SfxKind::UiConfirm);
                    self.start_new_game(audio);
                }
                1 => {
                    audio.play_sfx(SfxKind::UiConfirm);
                    self.return_mode = Some(Mode::Title);
                    self.mode = Mode::Controls;
                }
                _ => self.request_quit(),
            }
        }
    }

    fn update_controls(&mut self, audio: &mut AudioEngine) {
        if self.input.pressed_once(KeyCode::Escape)
            || self.input.pressed_once(KeyCode::Enter)
            || self.input.pressed_once(KeyCode::KeyE)
        {
            audio.play_sfx(SfxKind::UiConfirm);
            self.mode = self.return_mode.take().unwrap_or(Mode::Title);
        }
    }

    fn update_paused(&mut self, audio: &mut AudioEngine) {
        if self.input.pressed_once(KeyCode::ArrowUp) || self.input.pressed_once(KeyCode::KeyW) {
            self.pause_index = (self.pause_index + 2) % 3;
            audio.play_sfx(SfxKind::UiMove);
        }
        if self.input.pressed_once(KeyCode::ArrowDown) || self.input.pressed_once(KeyCode::KeyS) {
            self.pause_index = (self.pause_index + 1) % 3;
            audio.play_sfx(SfxKind::UiMove);
        }
        if self.input.pressed_once(KeyCode::Escape) {
            audio.play_sfx(SfxKind::UiConfirm);
            self.mode = Mode::Playing;
        } else if self.input.pressed_once(KeyCode::Enter) || self.input.pressed_once(KeyCode::KeyE)
        {
            audio.play_sfx(SfxKind::UiConfirm);
            match self.pause_index {
                0 => self.mode = Mode::Playing,
                1 => self.restart_chapter(audio),
                _ => {
                    self.mode = Mode::Title;
                    self.set_chapter(Chapter::Childhood);
                }
            }
        }
    }

    fn update_game_over(&mut self, audio: &mut AudioEngine) {
        if self.input.pressed_once(KeyCode::KeyR)
            || self.input.pressed_once(KeyCode::Enter)
            || self.input.pressed_once(KeyCode::KeyE)
        {
            audio.play_sfx(SfxKind::UiConfirm);
            self.restart_chapter(audio);
        }
        if self.input.pressed_once(KeyCode::Escape) {
            audio.play_sfx(SfxKind::UiConfirm);
            self.mode = Mode::Title;
            self.set_chapter(Chapter::Childhood);
        }
    }

    fn update_ending(&mut self, audio: &mut AudioEngine) {
        if self.input.pressed_once(KeyCode::Enter) || self.input.pressed_once(KeyCode::KeyE) {
            audio.play_sfx(SfxKind::UiConfirm);
            self.ending_free_roam = true;
            self.mode = Mode::Playing;
        }
        if self.input.pressed_once(KeyCode::Escape) {
            audio.play_sfx(SfxKind::UiConfirm);
            self.mode = Mode::Title;
            self.set_chapter(Chapter::Childhood);
        }
    }

    fn update_playing(&mut self, dt: f32, audio: &mut AudioEngine) {
        if self.input.pressed_once(KeyCode::Escape) {
            audio.play_sfx(SfxKind::UiConfirm);
            self.mode = Mode::Paused;
            self.pause_index = 0;
            return;
        }

        if let Some(dialogue) = self.dialogue.as_mut() {
            dialogue.timer += dt;
            let target_chars = dialogue.lines[dialogue.index].text.chars().count();
            let new_chars = ((dialogue.timer * 48.0) as usize).min(target_chars);
            if new_chars > dialogue.visible_chars {
                dialogue.visible_chars = new_chars;
                if new_chars % 4 == 0 {
                    audio.play_sfx(SfxKind::DialogueTick);
                }
            }
            if self.input.pressed_once(KeyCode::KeyE)
                || self.input.pressed_once(KeyCode::Enter)
                || self.input.pressed_once(KeyCode::Space)
            {
                if dialogue.visible_chars < target_chars {
                    dialogue.visible_chars = target_chars;
                    dialogue.timer = 99.0;
                } else if dialogue.index + 1 < dialogue.lines.len() {
                    dialogue.index += 1;
                    dialogue.visible_chars = 0;
                    dialogue.timer = 0.0;
                    audio.play_sfx(SfxKind::UiMove);
                } else {
                    let action = dialogue.on_complete;
                    self.dialogue = None;
                    if let Some(action) = action {
                        self.apply_story_action(action, audio);
                    }
                }
            }
            self.update_camera(dt, audio);
            return;
        }

        if self.hit_stop > 0.0 {
            self.hit_stop -= dt;
            self.update_camera(dt, audio);
            return;
        }

        self.update_player(dt, audio);
        self.update_enemies(dt, audio);
        self.update_plots(dt);
        self.update_voyage(dt, audio);
        self.update_interactions(audio);
        self.update_camera(dt, audio);
        self.check_story_progress(audio);
    }

    fn update_player(&mut self, dt: f32, audio: &mut AudioEngine) {
        let mut player = self.player.clone();
        player.flash = (player.flash - dt * 4.0).max(0.0);
        player.invuln = (player.invuln - dt).max(0.0);
        player.dodge_cooldown = (player.dodge_cooldown - dt).max(0.0);
        player.damage_cooldown = (player.damage_cooldown - dt).max(0.0);
        player.attack_timer = (player.attack_timer - dt).max(0.0);
        player.stamina = (player.stamina + dt * 18.0).min(player.max_stamina);

        let mut move_input = Vec2::ZERO;
        if self.input.is_down(KeyCode::KeyW) || self.input.is_down(KeyCode::ArrowUp) {
            move_input.y += 1.0;
        }
        if self.input.is_down(KeyCode::KeyS) || self.input.is_down(KeyCode::ArrowDown) {
            move_input.y -= 1.0;
        }
        if self.input.is_down(KeyCode::KeyA) || self.input.is_down(KeyCode::ArrowLeft) {
            move_input.x -= 1.0;
        }
        if self.input.is_down(KeyCode::KeyD) || self.input.is_down(KeyCode::ArrowRight) {
            move_input.x += 1.0;
        }

        let sprinting = self.input.is_down(KeyCode::ShiftLeft) && player.stamina > 3.0;
        let speed = if sprinting { 7.2 } else { 4.6 };
        if sprinting {
            player.stamina -= dt * 10.0;
        }

        if self.input.is_down(KeyCode::Space)
            && player.dodge_cooldown <= 0.0
            && player.stamina >= 18.0
            && player.dodge_timer <= 0.0
        {
            player.dodge_timer = 0.42;
            player.dodge_cooldown = 0.55;
            player.invuln = 0.45;
            player.stamina -= 18.0;
            audio.play_sfx(SfxKind::DodgeWhoosh);
        }

        if (self.input.attack_pressed || self.input.pressed_once(KeyCode::KeyJ))
            && player.attack_timer <= 0.0
            && player.dodge_timer <= 0.0
            && player.stamina >= 8.0
        {
            player.attack_timer = if player.is_child { 0.38 } else { 0.45 };
            player.attack_hit_done = false;
            player.stamina -= 8.0;
            audio.play_sfx(if player.is_child {
                SfxKind::Slash
            } else {
                SfxKind::HeavySlash
            });
        }

        let forward = Vec3::new(-self.camera.yaw.sin(), 0.0, -self.camera.yaw.cos());
        let right = Vec3::new(forward.z, 0.0, -forward.x);
        let mut desired = Vec3::ZERO;
        if move_input.length_squared() > 0.001 {
            let normalized = move_input.normalize();
            desired = right * normalized.x + forward * normalized.y;
            desired.y = 0.0;
            desired = desired.normalize_or_zero();
            player.yaw = desired.z.atan2(desired.x) + PI * 0.5;
            player.walk_anim += dt * (if sprinting { 11.0 } else { 7.5 });
        } else if player.dodge_timer > 0.0 {
            player.walk_anim += dt * 12.0;
        }

        if player.dodge_timer > 0.0 {
            let dodge_speed = 11.0 * (player.dodge_timer / 0.42).sqrt();
            desired = Vec3::new(player.yaw.sin(), 0.0, player.yaw.cos()) * dodge_speed * 0.22;
        }

        let mut new_pos = player.pos + desired * speed * dt;
        new_pos = self.resolve_movement(new_pos);
        player.pos = new_pos;
        self.player = player;

        self.resolve_player_attack(audio);
    }

    fn resolve_player_attack(&mut self, audio: &mut AudioEngine) {
        if self.player.attack_timer <= 0.0 || self.player.attack_hit_done {
            return;
        }
        if self.player.attack_timer > 0.25 {
            return;
        }
        let player_pos = self.player.pos;
        let forward = Vec3::new(self.player.yaw.sin(), 0.0, self.player.yaw.cos());
        let damage = if self.player.is_child { 14.0 } else { 26.0 };
        let range = if self.player.is_child { 1.9 } else { 2.3 };
        let mut hit_any = false;

        for enemy in self.enemies.iter_mut() {
            if enemy.state == EnemyState::Dead {
                continue;
            }
            let delta = enemy.pos - player_pos;
            let distance = delta.length();
            if distance > range {
                continue;
            }
            let dir = delta.normalize_or_zero();
            if forward.dot(dir) < 0.25 {
                continue;
            }
            enemy.hp = (enemy.hp - damage).max(0.0);
            enemy.flash = 1.0;
            enemy.state = EnemyState::Stagger;
            enemy.timer = 0.28;
            hit_any = true;
            if enemy.hp <= 0.0 {
                enemy.state = EnemyState::Dead;
                enemy.dead_timer = 0.0;
                audio.play_sfx(SfxKind::HitImpact);
            }
        }

        if hit_any {
            self.player.attack_hit_done = true;
            self.trauma = (self.trauma + 0.35).min(1.0);
            self.hit_stop = 0.04;
            audio.play_sfx(SfxKind::HitImpact);
            self.spawn_burst(player_pos + Vec3::Y, 10, Vec4::new(1.0, 0.75, 0.35, 1.0));
        }
    }

    fn update_enemies(&mut self, dt: f32, audio: &mut AudioEngine) {
        let player_pos = self.player.pos;
        for enemy_index in 0..self.enemies.len() {
            let mut enemy = self.enemies[enemy_index].clone();
            enemy.flash = (enemy.flash - dt * 4.0).max(0.0);
            if enemy.state == EnemyState::Dead {
                enemy.dead_timer += dt;
                self.enemies[enemy_index] = enemy;
                continue;
            }

            let to_player = player_pos - enemy.pos;
            let distance = to_player.length();
            let forward_to_player = to_player.normalize_or_zero();
            match enemy.state {
                EnemyState::Idle => {
                    if distance < 24.0 {
                        enemy.state = EnemyState::Chase;
                    }
                }
                EnemyState::Chase => {
                    if distance < 2.2 {
                        enemy.state = EnemyState::Windup;
                        enemy.timer = match enemy.kind {
                            EnemyKind::Vardhan => 0.62,
                            EnemyKind::Berserker => 0.48,
                            EnemyKind::Raider => 0.55,
                        };
                        enemy.attack_hit_done = false;
                    } else {
                        let speed = match enemy.kind {
                            EnemyKind::Vardhan => 3.6,
                            EnemyKind::Berserker => 4.4,
                            EnemyKind::Raider => 3.8,
                        };
                        enemy.pos += forward_to_player * speed * dt;
                        enemy.yaw = forward_to_player.z.atan2(forward_to_player.x) + PI * 0.5;
                        enemy.walk_anim += dt * 8.0;
                    }
                }
                EnemyState::Windup => {
                    enemy.timer -= dt;
                    if enemy.timer <= 0.0 {
                        if distance < 2.8 {
                            self.damage_player(
                                match enemy.kind {
                                    EnemyKind::Vardhan => 18.0,
                                    EnemyKind::Berserker => 14.0,
                                    EnemyKind::Raider => 10.0,
                                },
                                forward_to_player,
                                audio,
                            );
                        }
                        enemy.state = EnemyState::Recover;
                        enemy.timer = 0.45;
                    }
                }
                EnemyState::Recover => {
                    enemy.timer -= dt;
                    if enemy.timer <= 0.0 {
                        enemy.state = EnemyState::Chase;
                    }
                }
                EnemyState::Stagger => {
                    enemy.timer -= dt;
                    if enemy.timer <= 0.0 {
                        enemy.state = EnemyState::Chase;
                    }
                }
                EnemyState::Dead => {}
            }

            enemy.pos.y = self.terrain_height(self.chapter, enemy.pos.x, enemy.pos.z);
            // Gentle separation so raiders do not stack into a single shape.
            for (other_index, other) in self.enemies.iter().enumerate() {
                if other_index == enemy_index {
                    continue;
                }
                let delta = enemy.pos - other.pos;
                let d = delta.length();
                if d < 1.5 && d > 0.001 {
                    enemy.pos += delta.normalize() * (1.5 - d) * 0.5 * dt * 8.0;
                }
            }
            self.enemies[enemy_index] = enemy;
        }

        self.enemies.retain(|e| !(e.state == EnemyState::Dead && e.dead_timer > 8.0));
    }

    fn update_plots(&mut self, dt: f32) {
        for plot in &mut self.plots {
            if plot.stage == CropStage::Planted || plot.stage == CropStage::Growing {
                plot.growth = (plot.growth + dt * 0.14).min(1.0);
                if plot.growth >= 1.0 {
                    plot.stage = CropStage::Ready;
                } else if plot.growth > 0.35 {
                    plot.stage = CropStage::Growing;
                }
            }
        }
    }

    fn update_voyage(&mut self, dt: f32, audio: &mut AudioEngine) {
        if self.chapter != Chapter::Voyage69 {
            return;
        }

        self.voyage_time += dt;
        let new_day = (self.voyage_time.floor() as u32).min(69);
        if new_day != self.voyage_day {
            self.voyage_day = new_day;
            audio.play_sfx(SfxKind::WaterSplash);
        }

        if story::voyage_entry(self.voyage_day).is_some() && self.next_voyage_dialog != self.voyage_day {
            self.next_voyage_dialog = self.voyage_day;
            self.start_dialogue(story::voyage_entry(self.voyage_day).unwrap(), None);
        }

        // Sail control.
        let steer = {
            let mut s = 0.0;
            if self.input.is_down(KeyCode::KeyA) || self.input.is_down(KeyCode::ArrowLeft) {
                s -= 1.0;
            }
            if self.input.is_down(KeyCode::KeyD) || self.input.is_down(KeyCode::ArrowRight) {
                s += 1.0;
            }
            s
        };
        self.boat_yaw += steer * dt * 0.9;
        let target_speed = if self.input.is_down(KeyCode::KeyW) {
            9.0
        } else if self.input.is_down(KeyCode::KeyS) {
            3.0
        } else {
            5.5
        };
        self.boat_speed += (target_speed - self.boat_speed) * dt.min(1.0) * 1.6;

        let forward = Vec3::new(self.boat_yaw.sin(), 0.0, self.boat_yaw.cos());
        let velocity = forward * self.boat_speed;

        // Spawn obstacles ahead and drift them past the boat.
        if self.obstacles.len() < 16
            && self.rng.next_f32() < dt * 0.55
        {
            let lateral = (self.rng.next_f32() - 0.5) * 52.0;
            let ahead = 78.0 + self.rng.next_f32() * 20.0;
            let pos = Vec3::new(lateral, 0.0, ahead) - velocity * 0.2;
            let kind = if self.rng.next_f32() < 0.6 {
                MeshKind::Iceberg
            } else {
                MeshKind::Boulder
            };
            self.obstacles.push(Obstacle {
                pos,
                radius: if kind == MeshKind::Iceberg { 3.6 } else { 2.2 },
                kind,
                yaw: self.rng.next_f32() * TAU,
                scale: 0.8 + self.rng.next_f32() * 0.7,
            });
        }

        for obstacle in &mut self.obstacles {
            obstacle.pos -= velocity * dt;
            obstacle.yaw += dt * 0.05;
        }
        self.obstacles.retain(|o| o.pos.z > -110.0);

        let boat_pos = Vec3::ZERO;
        for obstacle in &self.obstacles {
            let delta = obstacle.pos - boat_pos;
            let dist = delta.length();
            if dist < obstacle.radius + 2.5 {
                self.hull = (self.hull - 22.0).max(0.0);
                self.trauma = (self.trauma + 0.55).min(1.0);
                self.damage_flash = 1.0;
                self.hit_stop = 0.06;
                audio.play_sfx(SfxKind::HitImpact);
                self.spawn_burst(boat_pos + Vec3::Y, 18, Vec4::new(0.8, 0.92, 1.0, 1.0));
                break;
            }
        }

        if self.hull <= 0.0 {
            self.game_over_reason =
                "The sea claimed the boat before Ganja Land could be found.".to_string();
            self.mode = Mode::GameOver;
            return;
        }

        if self.voyage_time >= 69.0 {
            self.start_dialogue(story::arrival(), Some(StoryAction::StartGanjaLand));
        }
    }

    fn update_interactions(&mut self, audio: &mut AudioEngine) {
        self.interact_prompt = None;
        self.interact_marker = None;
        self.interact_target = None;
        let mut best_distance = 2.6_f32;

        for (index, npc) in self.npcs.iter().enumerate() {
            let dist = (npc.pos - self.player.pos).length();
            if dist < best_distance {
                best_distance = dist;
                let prompt = match (self.chapter, npc.kind) {
                    (Chapter::Childhood, NpcKind::Rohit) => "Speak with Rohit",
                    (Chapter::BoatBuilding, NpcKind::Shlok) => {
                        if self.timber_collected >= 6 {
                            "Tell Shlok the boat is ready"
                        } else {
                            "Ask Shlok about the boat"
                        }
                    }
                    (Chapter::GanjaLand, NpcKind::Shlok) => {
                        if self.harvest_count >= 4 {
                            "Share the first harvest with Shlok"
                        } else {
                            "Talk to Shlok"
                        }
                    }
                    _ => continue,
                };
                self.interact_prompt = Some(prompt.to_string());
                self.interact_marker = Some(npc.pos + Vec3::new(0.0, 2.3, 0.0));
                self.interact_target = Some(InteractTarget::Npc(index));
            }
        }

        for (index, prop) in self.props.iter().enumerate() {
            if !prop.active || !prop.timber {
                continue;
            }
            let dist = (prop.pos - self.player.pos).length();
            if dist < best_distance {
                best_distance = dist;
                self.interact_prompt = Some("Gather timber".to_string());
                self.interact_marker = Some(prop.pos + Vec3::new(0.0, 3.4, 0.0));
                self.interact_target = Some(InteractTarget::Timber(index));
            }
        }

        for (index, plot) in self.plots.iter().enumerate() {
            let dist = (plot.pos - self.player.pos).length();
            if dist < best_distance {
                best_distance = dist;
                let prompt = match plot.stage {
                    CropStage::Unworked => "Till the soil",
                    CropStage::Tilled => "Plant the seed",
                    CropStage::Planted | CropStage::Growing => "Tend the crop",
                    CropStage::Ready => "Harvest the crop",
                };
                self.interact_prompt = Some(prompt.to_string());
                self.interact_marker = Some(plot.pos + Vec3::new(0.0, 1.4, 0.0));
                self.interact_target = Some(InteractTarget::Plot(index));
            }
        }

        if self.input.pressed_once(KeyCode::KeyE) {
            if let Some(target) = self.interact_target {
                self.handle_interact(target, audio);
            }
        }
    }

    fn handle_interact(&mut self, target: InteractTarget, audio: &mut AudioEngine) {
        match target {
            InteractTarget::Npc(index) => {
                let npc_kind = self.npcs[index].kind;
                match (self.chapter, npc_kind) {
                    (Chapter::Childhood, NpcKind::Rohit) => {
                        self.start_dialogue(
                            story::rohit_before_raid(),
                            Some(StoryAction::StartRaidCombat),
                        );
                    }
                    (Chapter::BoatBuilding, NpcKind::Shlok) => {
                        if self.timber_collected >= 6 {
                            self.start_dialogue(
                                story::boat_ready(),
                                Some(StoryAction::StartVoyage),
                            );
                        } else {
                            self.start_dialogue(
                                vec![DialogueLine {
                                    speaker: "SHLOK PARMAR",
                                    text: "The hull still needs good timber. Gather six lengths and I will shape the sail while you work.",
                                    color: story::SHLOK,
                                }],
                                None,
                            );
                        }
                    }
                    (Chapter::GanjaLand, NpcKind::Shlok) => {
                        if self.harvest_count >= 4 {
                            self.start_dialogue(
                                story::first_harvest(),
                                Some(StoryAction::StartFamilyEnding),
                            );
                        } else {
                            self.start_dialogue(
                                vec![DialogueLine {
                                    speaker: "SHLOK PARMAR",
                                    text: "Four healthy harvests will be enough to call this home. Work beside me, Suraj.",
                                    color: story::SHLOK,
                                }],
                                None,
                            );
                        }
                    }
                    _ => {}
                }
            }
            InteractTarget::Timber(index) => {
                let prop_pos = self.props.get(index).map(|p| p.pos + Vec3::Y);
                let can_interact = self.props.get(index).map_or(false, |p| p.timber && p.active);
                if can_interact {
                    if let Some(prop) = self.props.get_mut(index) {
                        prop.active = false;
                    }
                    self.timber_collected += 1;
                    audio.play_sfx(SfxKind::WoodChop);
                    if let Some(pos) = prop_pos {
                        self.spawn_burst(pos, 10, Vec4::new(0.7, 0.5, 0.25, 1.0));
                    }
                    self.trauma = (self.trauma + 0.18).min(1.0);
                    let stage = match self.timber_collected {
                        0..=1 => MeshKind::BoatStage1,
                        2..=3 => MeshKind::BoatStage2,
                        4..=5 => MeshKind::BoatStage3,
                        _ => MeshKind::BoatStage4,
                    };
                    if let Some(boat) = self.props.iter_mut().find(|p| !p.timber && matches!(p.kind, MeshKind::BoatStage1 | MeshKind::BoatStage2 | MeshKind::BoatStage3 | MeshKind::BoatStage4)) {
                        boat.kind = stage;
                    }
                    if self.timber_collected >= 6 {
                        self.objective = "Tell Shlok the boat is ready.".to_string();
                    } else {
                        self.objective = self.chapter_objective(self.chapter, self.timber_collected, 0, false);
                    }
                }
            }
            InteractTarget::Plot(index) => {
                let plot_pos = self.plots.get(index).map(|p| p.pos + Vec3::Y * 0.6);
                let mut harvested = false;
                if let Some(plot) = self.plots.get_mut(index) {
                    match plot.stage {
                        CropStage::Unworked => {
                            plot.stage = CropStage::Tilled;
                            audio.play_sfx(SfxKind::HoeTill);
                        }
                        CropStage::Tilled => {
                            plot.stage = CropStage::Planted;
                            plot.growth = 0.0;
                            audio.play_sfx(SfxKind::HoeTill);
                        }
                        CropStage::Planted | CropStage::Growing => {
                            audio.play_sfx(SfxKind::WaterSplash);
                        }
                        CropStage::Ready => {
                            plot.stage = CropStage::Unworked;
                            plot.growth = 0.0;
                            harvested = true;
                            audio.play_sfx(SfxKind::HarvestChime);
                        }
                    }
                }
                if harvested {
                    self.harvest_count += 1;
                    if self.harvest_count >= 4 {
                        self.objective = "Share the first harvest with Shlok.".to_string();
                    } else {
                        self.objective = self.chapter_objective(self.chapter, 0, self.harvest_count, false);
                    }
                    if let Some(pos) = plot_pos {
                        self.spawn_burst(pos, 10, Vec4::new(0.98, 0.82, 0.28, 1.0));
                    }
                }
            }
        }
    }

    fn check_story_progress(&mut self, audio: &mut AudioEngine) {
        if self.chapter == Chapter::ArnalaRaid {
            if self.raid_stage == 1 {
                let alive = self.enemies.iter().any(|e| e.state != EnemyState::Dead);
                if !alive {
                    self.raid_stage = 2;
                    self.spawn_raid_boss();
                }
            } else if self.current_boss.is_some() {
                let boss_dead = self.current_boss.map_or(true, |i| self.enemies.get(i).map_or(true, |e| e.state == EnemyState::Dead));
                if boss_dead && !self.boss_defeated {
                    self.boss_defeated = true;
                    self.current_boss = None;
                    self.start_dialogue(story::first_duel_end(), Some(StoryAction::StartTenWinters));
                }
            }
        } else if self.chapter == Chapter::TenWinters {
            let alive = self.enemies.iter().any(|e| e.state != EnemyState::Dead);
            if !alive {
                if self.wave_delay <= 0.0 {
                    self.wave_delay = 1.2;
                } else {
                    self.wave_delay -= 1.0 / 60.0;
                    if self.wave_delay <= 0.0 {
                        self.advance_winter_wave(audio);
                    }
                }
            }
        }
    }

    fn advance_winter_wave(&mut self, audio: &mut AudioEngine) {
        self.wave_delay = 0.0;
        match self.winter_wave {
            0 => {
                self.winter_wave = 1;
                self.spawn_winter_wave(1);
                if let Some(lines) = story::revenge_year(4) {
                    self.start_dialogue(lines, None);
                }
            }
            1 => {
                self.winter_wave = 2;
                self.spawn_winter_wave(2);
                if let Some(lines) = story::revenge_year(7) {
                    self.start_dialogue(lines, None);
                }
            }
            2 => {
                self.winter_wave = 3;
                self.spawn_winter_wave(3);
            }
            _ => {
                self.start_dialogue(story::revenge_end(), Some(StoryAction::StartBoatBuilding));
            }
        }
        audio.play_sfx(SfxKind::Thunder);
    }

    fn apply_story_action(&mut self, action: StoryAction, audio: &mut AudioEngine) {
        match action {
            StoryAction::StartRaidCombat => {
                self.set_chapter(Chapter::ArnalaRaid);
                self.start_dialogue(story::raid_opening(), Some(StoryAction::SpawnRaidBoss));
            }
            StoryAction::SpawnRaidBoss => {
                self.spawn_raid_boss();
            }
            StoryAction::StartTenWinters => {
                self.set_chapter(Chapter::TenWinters);
                self.spawn_winter_wave(0);
            }
            StoryAction::SpawnWinterWave(wave) => {
                self.winter_wave = wave;
                self.spawn_winter_wave(wave);
            }
            StoryAction::StartBoatBuilding => {
                self.set_chapter(Chapter::BoatBuilding);
            }
            StoryAction::StartVoyage => {
                self.set_chapter(Chapter::Voyage69);
            }
            StoryAction::StartGanjaLand => {
                self.set_chapter(Chapter::GanjaLand);
            }
            StoryAction::StartFamilyEnding => {
                self.family_spawned = true;
                self.spawn_family();
                self.start_dialogue(story::family_ending(), Some(StoryAction::CompleteSaga));
            }
            StoryAction::CompleteSaga => {
                self.mode = Mode::Ending;
                self.objective = "Live peacefully on Ganja Land. Farm, explore, and be with your family.".to_string();
            }
        }
        audio.play_sfx(SfxKind::UiConfirm);
    }

    fn start_new_game(&mut self, audio: &mut AudioEngine) {
        self.set_chapter(Chapter::Childhood);
        self.mode = Mode::Playing;
        self.start_dialogue(story::opening(), None);
        audio.set_mood(Chapter::Childhood.mood());
    }

    fn start_preview(&mut self, chapter: Chapter) {
        self.set_chapter(chapter);
        self.mode = Mode::Playing;
        match chapter {
            Chapter::ArnalaRaid => self.spawn_raid_boss(),
            Chapter::TenWinters => self.spawn_winter_wave(2),
            _ => {}
        }
    }

    fn restart_chapter(&mut self, audio: &mut AudioEngine) {
        let chapter = self.chapter;
        self.set_chapter(chapter);
        self.mode = Mode::Playing;
        match chapter {
            Chapter::ArnalaRaid => self.spawn_raid_boss(),
            Chapter::TenWinters => self.spawn_winter_wave(0),
            _ => {}
        }
        audio.set_mood(chapter.mood());
    }

    pub fn set_chapter(&mut self, chapter: Chapter) {
        self.chapter = chapter;
        self.chapter_time = 0.0;
        self.chapter_title_timer = 0.0;
        self.fade_in = 0.0;
        self.dialogue = None;
        self.enemies.clear();
        self.npcs.clear();
        self.props.clear();
        self.plots.clear();
        self.obstacles.clear();
        self.fx_particles.clear();
        self.lights.clear();
        self.interact_prompt = None;
        self.interact_marker = None;
        self.interact_target = None;
        self.raid_stage = 0;
        self.winter_wave = 0;
        self.timber_collected = 0;
        self.harvest_count = 0;
        self.voyage_time = 0.0;
        self.voyage_day = 0;
        self.hull = 100.0;
        self.boat_yaw = 0.0;
        self.boat_speed = 5.0;
        self.family_spawned = false;
        self.boss_defeated = false;
        self.current_boss = None;
        self.next_voyage_dialog = 0;
        self.wave_delay = 0.0;
        self.objective_progress = None;
        self.game_over_reason.clear();
        self.env = self.chapter_environment(chapter);

        if chapter == Chapter::Voyage69 {
            self.terrain = None;
        } else {
            let gl = self.gl.clone();
            let new_terrain = unsafe {
                build_terrain_mesh(&gl, 90.0, 80, |x, z| {
                    let h = self.terrain_height(chapter, x, z);
                    (h, self.terrain_color(chapter, x, z, h))
                })
            };
            if let Ok(mesh) = new_terrain {
                self.terrain = Some(mesh);
            }
        }

        self.build_world(chapter);
        self.player = Player {
            pos: match chapter {
                Chapter::Childhood => Vec3::new(0.0, 0.0, 8.0),
                Chapter::ArnalaRaid => Vec3::new(0.0, 0.0, 8.0),
                Chapter::TenWinters => Vec3::new(0.0, 0.0, 6.0),
                Chapter::BoatBuilding => Vec3::new(0.0, 0.0, 4.0),
                Chapter::GanjaLand => Vec3::new(0.0, 0.0, 6.0),
                Chapter::Voyage69 => Vec3::ZERO,
            },
            yaw: 0.0,
            hp: 100.0,
            max_hp: 100.0,
            stamina: 100.0,
            max_stamina: 100.0,
            attack_timer: 0.0,
            attack_hit_done: false,
            dodge_timer: 0.0,
            dodge_cooldown: 0.0,
            invuln: 0.0,
            flash: 0.0,
            walk_anim: 0.0,
            is_child: matches!(chapter, Chapter::Childhood | Chapter::ArnalaRaid),
            damage_cooldown: 0.0,
        };
        self.player.pos.y = self.terrain_height(chapter, self.player.pos.x, self.player.pos.z);
        self.camera.focus = self.player.pos + Vec3::Y * 1.2;
        self.camera.current_pos = self.camera.focus + Vec3::new(0.0, 3.6, 6.6);
        self.camera.yaw = 0.0;
        self.camera.pitch = 0.5;
        self.camera.distance = 7.5;
        self.objective = self.chapter_objective(chapter, 0, 0, false);
    }

    fn build_world(&mut self, chapter: Chapter) {
        let mut add_prop = |kind, pos, yaw, scale, tint, collision, interactable, timber| {
            self.props.push(Prop {
                kind,
                pos,
                yaw,
                scale,
                tint,
                collision_radius: collision,
                interactable,
                active: true,
                timber,
            });
        };

        match chapter {
            Chapter::Childhood => {
                self.npcs.push(Npc { kind: NpcKind::Rohit, pos: Vec3::new(0.0, 0.0, -4.0), yaw: PI, walk_anim: 0.0 });
                self.npcs.push(Npc { kind: NpcKind::Shlok, pos: Vec3::new(5.0, 0.0, 6.0), yaw: -PI * 0.5, walk_anim: 0.0 });
                add_prop(MeshKind::Longhouse, Vec3::new(-8.0, 0.0, -8.0), 0.2, 1.0, Vec4::ONE, 5.0, false, false);
                add_prop(MeshKind::Longhouse, Vec3::new(8.0, 0.0, -4.0), -0.15, 1.0, Vec4::ONE, 5.0, false, false);
                add_prop(MeshKind::Barn, Vec3::new(14.0, 0.0, 4.0), 0.3, 1.0, Vec4::ONE, 4.0, false, false);
                add_prop(MeshKind::WindmillTower, Vec3::new(-16.0, 0.0, 2.0), 0.0, 1.0, Vec4::ONE, 2.5, false, false);
                add_prop(MeshKind::WindmillBlades, Vec3::new(-16.0, 7.5, 2.0), 0.0, 1.0, Vec4::ONE, 0.0, false, false);
                add_prop(MeshKind::Campfire, Vec3::new(0.0, 0.0, 2.0), 0.0, 1.0, Vec4::ONE, 1.0, false, false);
                add_prop(MeshKind::OakTree, Vec3::new(-18.0, 0.0, 10.0), 0.4, 1.2, Vec4::ONE, 1.5, false, false);
                add_prop(MeshKind::BlossomTree, Vec3::new(16.0, 0.0, 12.0), -0.3, 1.2, Vec4::ONE, 1.5, false, false);
                for i in 0..24 {
                    let x = ((i as f32 * 37.0) % 70.0) - 35.0;
                    let z = ((i as f32 * 53.0) % 70.0) - 35.0;
                    add_prop(MeshKind::GrassTuft, Vec3::new(x, 0.0, z), i as f32 * 0.7, 1.0, Vec4::ONE, 0.0, false, false);
                }
            }
            Chapter::ArnalaRaid => {
                add_prop(MeshKind::BurningLonghouse, Vec3::new(-8.0, 0.0, -8.0), 0.2, 1.0, Vec4::ONE, 5.0, false, false);
                add_prop(MeshKind::BurningLonghouse, Vec3::new(8.0, 0.0, -4.0), -0.15, 1.0, Vec4::ONE, 5.0, false, false);
                add_prop(MeshKind::Brazier, Vec3::new(0.0, 0.0, 2.0), 0.0, 1.0, Vec4::ONE, 1.0, false, false);
                add_prop(MeshKind::Boulder, Vec3::new(-14.0, 0.0, 6.0), 0.2, 1.0, Vec4::ONE, 1.8, false, false);
                add_prop(MeshKind::Boulder, Vec3::new(12.0, 0.0, 8.0), -0.4, 1.0, Vec4::ONE, 1.8, false, false);
                self.spawn_raid_wave();
            }
            Chapter::TenWinters => {
                add_prop(MeshKind::Campfire, Vec3::new(0.0, 0.0, 0.0), 0.0, 1.0, Vec4::ONE, 1.0, false, false);
                add_prop(MeshKind::PineTree, Vec3::new(-18.0, 0.0, -8.0), 0.2, 1.3, Vec4::ONE, 1.5, false, false);
                add_prop(MeshKind::PineTree, Vec3::new(16.0, 0.0, -10.0), -0.2, 1.2, Vec4::ONE, 1.5, false, false);
                add_prop(MeshKind::Boulder, Vec3::new(-10.0, 0.0, 10.0), 0.3, 1.0, Vec4::ONE, 1.8, false, false);
                add_prop(MeshKind::Boulder, Vec3::new(10.0, 0.0, 12.0), -0.2, 1.0, Vec4::ONE, 1.8, false, false);
                self.spawn_winter_wave(0);
            }
            Chapter::BoatBuilding => {
                self.npcs.push(Npc { kind: NpcKind::Shlok, pos: Vec3::new(4.0, 0.0, -14.0), yaw: PI * 0.5, walk_anim: 0.0 });
                add_prop(MeshKind::Pier, Vec3::new(0.0, 0.0, -24.0), 0.0, 1.0, Vec4::ONE, 2.0, false, false);
                add_prop(MeshKind::BoatStage1, Vec3::new(0.0, 0.0, -20.0), 0.0, 1.0, Vec4::ONE, 2.5, false, false);
                add_prop(MeshKind::Barn, Vec3::new(-14.0, 0.0, -4.0), 0.1, 1.0, Vec4::ONE, 4.0, false, false);
                add_prop(MeshKind::Campfire, Vec3::new(6.0, 0.0, -2.0), 0.0, 1.0, Vec4::ONE, 1.0, false, false);
                for i in 0..6 {
                    let x = -20.0 + i as f32 * 8.0;
                    let z = if i % 2 == 0 { 8.0 } else { 14.0 };
                    add_prop(MeshKind::OakTree, Vec3::new(x, 0.0, z), i as f32 * 0.7, 1.0, Vec4::ONE, 1.5, true, true);
                }
                for i in 0..20 {
                    let x = ((i as f32 * 29.0) % 70.0) - 35.0;
                    let z = ((i as f32 * 41.0) % 70.0) - 35.0;
                    add_prop(MeshKind::GrassTuft, Vec3::new(x, 0.0, z), i as f32 * 0.5, 1.0, Vec4::ONE, 0.0, false, false);
                }
            }
            Chapter::GanjaLand => {
                self.npcs.push(Npc { kind: NpcKind::Shlok, pos: Vec3::new(4.0, 0.0, 6.0), yaw: PI, walk_anim: 0.0 });
                add_prop(MeshKind::Longhouse, Vec3::new(-10.0, 0.0, 4.0), 0.2, 1.0, Vec4::ONE, 5.0, false, false);
                add_prop(MeshKind::Barn, Vec3::new(10.0, 0.0, 6.0), -0.2, 1.0, Vec4::ONE, 4.0, false, false);
                add_prop(MeshKind::WindmillTower, Vec3::new(16.0, 0.0, -2.0), 0.0, 1.0, Vec4::ONE, 2.5, false, false);
                add_prop(MeshKind::WindmillBlades, Vec3::new(16.0, 7.5, -2.0), 0.0, 1.0, Vec4::ONE, 0.0, false, false);
                add_prop(MeshKind::Campfire, Vec3::new(0.0, 0.0, 0.0), 0.0, 1.0, Vec4::ONE, 1.0, false, false);
                add_prop(MeshKind::BlossomTree, Vec3::new(-18.0, 0.0, -6.0), 0.2, 1.2, Vec4::ONE, 1.5, false, false);
                add_prop(MeshKind::BlossomTree, Vec3::new(18.0, 0.0, 12.0), -0.3, 1.2, Vec4::ONE, 1.5, false, false);
                for x in -2..=2 {
                    for z in -1..=1 {
                        self.plots.push(Plot {
                            pos: Vec3::new(x as f32 * 4.0, 0.0, z as f32 * 5.0 + 10.0),
                            stage: CropStage::Unworked,
                            growth: 0.0,
                        });
                    }
                }
                for i in 0..28 {
                    let x = ((i as f32 * 47.0) % 70.0) - 35.0;
                    let z = ((i as f32 * 61.0) % 70.0) - 35.0;
                    add_prop(MeshKind::GrassTuft, Vec3::new(x, 0.0, z), i as f32 * 0.6, 1.0, Vec4::ONE, 0.0, false, false);
                }
            }
            Chapter::Voyage69 => {
                self.npcs.push(Npc { kind: NpcKind::Shlok, pos: Vec3::new(0.0, 0.2, -1.0), yaw: PI, walk_anim: 0.0 });
                self.props.push(Prop {
                    kind: MeshKind::BoatStage4,
                    pos: Vec3::ZERO,
                    yaw: 0.0,
                    scale: 1.0,
                    tint: Vec4::ONE,
                    collision_radius: 0.0,
                    interactable: false,
                    active: true,
                    timber: false,
                });
            }
        }

        let mut props = std::mem::take(&mut self.props);
        for prop in &mut props {
            prop.pos.y = self.terrain_height(self.chapter, prop.pos.x, prop.pos.z);
        }
        self.props = props;

        let mut npcs = std::mem::take(&mut self.npcs);
        for npc in &mut npcs {
            npc.pos.y = self.terrain_height(self.chapter, npc.pos.x, npc.pos.z);
        }
        self.npcs = npcs;
    }

    fn spawn_family(&mut self) {
        self.npcs.push(Npc { kind: NpcKind::Raj, pos: Vec3::new(-3.0, 0.0, 3.0), yaw: PI * 0.5, walk_anim: 0.0 });
        self.npcs.push(Npc { kind: NpcKind::Sangitha, pos: Vec3::new(3.0, 0.0, 3.0), yaw: -PI * 0.5, walk_anim: 0.0 });
    }

    fn spawn_raid_wave(&mut self) {
        for i in 0..3 {
            let angle = i as f32 * (TAU / 3.0);
            let pos = Vec3::new(angle.cos() * 10.0, 0.0, angle.sin() * 10.0);
            self.enemies.push(Enemy {
                kind: EnemyKind::Raider,
                pos,
                yaw: 0.0,
                hp: 55.0,
                max_hp: 55.0,
                state: EnemyState::Idle,
                timer: 0.0,
                attack_hit_done: false,
                flash: 0.0,
                dead_timer: 0.0,
                walk_anim: 0.0,
            });
        }
        self.raid_stage = 1;
        self.objective = "Drive back Arnala's raiders.".to_string();
    }

    fn spawn_raid_boss(&mut self) {
        let boss = Enemy {
            kind: EnemyKind::Vardhan,
            pos: Vec3::new(0.0, 0.0, -12.0),
            yaw: 0.0,
            hp: 210.0,
            max_hp: 210.0,
            state: EnemyState::Chase,
            timer: 0.0,
            attack_hit_done: false,
            flash: 0.0,
            dead_timer: 0.0,
            walk_anim: 0.0,
        };
        self.current_boss = Some(self.enemies.len());
        self.enemies.push(boss);
        self.objective = "Duel Vardhan of Arnala.".to_string();
    }

    fn spawn_winter_wave(&mut self, wave: usize) {
        self.enemies.clear();
        self.current_boss = None;
        let count = match wave {
            0 => 2,
            1 => 3,
            2 => 3,
            _ => 1,
        };
        for i in 0..count {
            let angle = i as f32 * (TAU / count.max(1) as f32);
            let pos = Vec3::new(angle.cos() * 12.0, 0.0, angle.sin() * 12.0);
            self.enemies.push(Enemy {
                kind: if wave == 3 { EnemyKind::Vardhan } else { EnemyKind::Berserker },
                pos,
                yaw: 0.0,
                hp: if wave == 3 { 240.0 } else { 70.0 },
                max_hp: if wave == 3 { 240.0 } else { 70.0 },
                state: EnemyState::Chase,
                timer: 0.0,
                attack_hit_done: false,
                flash: 0.0,
                dead_timer: 0.0,
                walk_anim: 0.0,
            });
        }
        if wave == 3 {
            self.current_boss = Some(0);
            self.objective = "Face Vardhan one last time.".to_string();
        } else {
            self.objective = format!("Survive winter duel {} of 3.", wave + 1);
        }
    }

    fn start_dialogue(&mut self, lines: Vec<DialogueLine>, on_complete: Option<StoryAction>) {
        self.dialogue = Some(DialogueState {
            lines,
            index: 0,
            visible_chars: 0,
            timer: 0.0,
            on_complete,
        });
    }

    fn damage_player(&mut self, amount: f32, direction: Vec3, audio: &mut AudioEngine) {
        if self.player.invuln > 0.0 || self.player.damage_cooldown > 0.0 {
            return;
        }
        self.player.hp = (self.player.hp - amount).max(0.0);
        self.player.flash = 1.0;
        self.player.damage_cooldown = 0.35;
        self.trauma = (self.trauma + 0.55).min(1.0);
        self.damage_flash = 1.0;
        self.hit_stop = 0.05;
        audio.play_sfx(SfxKind::HitImpact);
        self.spawn_burst(self.player.pos + Vec3::Y, 10, Vec4::new(1.0, 0.35, 0.25, 1.0));
        if self.player.hp <= 0.0 {
            self.game_over_reason = "Suraj fell. The saga ends here... for now.".to_string();
            self.mode = Mode::GameOver;
        }
    }

    fn update_camera(&mut self, _dt: f32, _audio: &mut AudioEngine) {
        let mouse_delta = self.input.mouse_delta;
        self.camera.yaw -= mouse_delta.x * 0.0026;
        self.camera.pitch = (self.camera.pitch + mouse_delta.y * 0.0022).clamp(0.08, 1.15);

        let target_focus = if self.chapter == Chapter::Voyage69 {
            Vec3::new(0.0, 1.4, 0.0)
        } else {
            self.player.pos + Vec3::Y * 1.2
        };
        self.camera.focus = target_focus;

        let distance = if self.dialogue.is_some() { 4.5 } else { 7.5 };
        self.camera.distance = distance;
        let orbit = Vec3::new(
            self.camera.yaw.sin() * self.camera.pitch.cos(),
            self.camera.pitch.sin(),
            self.camera.yaw.cos() * self.camera.pitch.cos(),
        ) * distance;
        let desired = target_focus + orbit;
        let min_y = self.terrain_height(self.chapter, desired.x, desired.z) + 0.8;
        self.camera.current_pos = Vec3::new(desired.x, desired.y.max(min_y), desired.z);
    }

    pub fn render_scene(&mut self) -> RenderScene<'_> {
        self.build_scene_items();
        let camera = Camera {
            position: self.camera.current_pos,
            target: self.camera.focus,
            fov_y: 55.0_f32.to_radians(),
            near: 0.1,
            far: 400.0,
        };
        let boat_position = if self.chapter == Chapter::Voyage69 {
            Vec3::ZERO
        } else {
            Vec3::new(0.0, -1000.0, 0.0)
        };
        RenderScene {
            terrain: self.terrain.as_ref(),
            ocean: self.ocean.as_ref(),
            items: &self.scene_items,
            lights: &self.lights,
            particles: &self.particles,
            camera,
            environment: self.env,
            boat_position,
            time: self.time,
        }
    }

    fn resolve_movement(&self, mut pos: Vec3) -> Vec3 {
        pos.y = self.terrain_height(self.chapter, pos.x, pos.z);
        for prop in &self.props {
            if !prop.active || prop.collision_radius <= 0.0 {
                continue;
            }
            let delta = pos.xz() - prop.pos.xz();
            let dist = delta.length();
            if dist < prop.collision_radius {
                let dir = delta.normalize_or_zero();
                pos.x = prop.pos.x + dir.x * prop.collision_radius;
                pos.z = prop.pos.z + dir.y * prop.collision_radius;
            }
        }
        match self.chapter {
            Chapter::Childhood | Chapter::ArnalaRaid | Chapter::TenWinters => {
                pos.x = pos.x.clamp(-70.0, 70.0);
                pos.z = pos.z.clamp(-70.0, 70.0);
            }
            Chapter::BoatBuilding => {
                pos.x = pos.x.clamp(-70.0, 70.0);
                pos.z = pos.z.clamp(-18.0, 70.0);
            }
            Chapter::GanjaLand => {
                let radius = pos.xz().length();
                if radius > 55.0 {
                    let dir = pos.xz().normalize_or_zero();
                    pos.x = dir.x * 55.0;
                    pos.z = dir.y * 55.0;
                }
            }
            Chapter::Voyage69 => {}
        }
        pos
    }

    fn terrain_height(&self, chapter: Chapter, x: f32, z: f32) -> f32 {
        match chapter {
            Chapter::Voyage69 => 0.0,
            Chapter::BoatBuilding => {
                let base = 1.2 + (x * 0.11).sin() * 0.5 + (z * 0.13).cos() * 0.5;
                if z < -18.0 {
                    base - (18.0 - z) * 0.55
                } else {
                    base
                }
            }
            Chapter::GanjaLand => {
                let r = (x * x + z * z).sqrt();
                let base = 2.0 + (x * 0.09).sin() * 0.6 + (z * 0.08).cos() * 0.5;
                if r > 40.0 {
                    base - (r - 40.0) * 0.45
                } else {
                    base
                }
            }
            Chapter::TenWinters => {
                let r = (x * x + z * z).sqrt();
                let base = 1.4 + (x * 0.1).sin() * 0.8 + (z * 0.1).cos() * 0.7;
                if r > 55.0 {
                    base - (r - 55.0) * 0.4
                } else {
                    base
                }
            }
            _ => {
                let r = (x * x + z * z).sqrt();
                let base = 1.5 + (x * 0.12).sin() * 0.7 + (z * 0.12).cos() * 0.7;
                if r > 50.0 {
                    base - (r - 50.0) * 0.45
                } else {
                    base
                }
            }
        }
    }

    fn terrain_color(&self, chapter: Chapter, x: f32, z: f32, h: f32) -> Vec4 {
        let _ = (x, z);
        match chapter {
            Chapter::TenWinters => {
                if h > 0.0 {
                    Vec4::new(0.88, 0.92, 0.98, 1.0)
                } else {
                    Vec4::new(0.25, 0.32, 0.40, 1.0)
                }
            }
            Chapter::GanjaLand => {
                if h > 0.0 {
                    Vec4::new(0.30, 0.62, 0.34, 1.0)
                } else {
                    Vec4::new(0.80, 0.75, 0.58, 1.0)
                }
            }
            Chapter::BoatBuilding => {
                if h > 0.0 {
                    Vec4::new(0.42, 0.64, 0.34, 1.0)
                } else {
                    Vec4::new(0.80, 0.75, 0.58, 1.0)
                }
            }
            Chapter::ArnalaRaid => {
                if h > 0.0 {
                    Vec4::new(0.35, 0.30, 0.24, 1.0)
                } else {
                    Vec4::new(0.24, 0.20, 0.16, 1.0)
                }
            }
            _ => {
                if h > 0.0 {
                    Vec4::new(0.36, 0.62, 0.34, 1.0)
                } else {
                    Vec4::new(0.80, 0.75, 0.58, 1.0)
                }
            }
        }
    }

    fn chapter_environment(&self, chapter: Chapter) -> Environment {
        let mut env = Environment::default();
        match chapter {
            Chapter::Childhood => {
                env.sun_color = Vec3::new(1.0, 0.88, 0.68);
                env.fog_color = Vec3::new(0.70, 0.78, 0.85);
                env.sky_top = Vec3::new(0.18, 0.42, 0.72);
                env.sky_horizon = Vec3::new(0.85, 0.78, 0.68);
                env.cloud_cover = 0.35;
                env.wind_strength = 0.55;
            }
            Chapter::ArnalaRaid => {
                env.sun_color = Vec3::new(0.55, 0.36, 0.24);
                env.fog_color = Vec3::new(0.25, 0.20, 0.20);
                env.sky_top = Vec3::new(0.14, 0.12, 0.18);
                env.sky_horizon = Vec3::new(0.45, 0.25, 0.20);
                env.storminess = 0.55;
                env.cloud_cover = 0.75;
                env.wind_strength = 0.9;
                env.fog_density = 0.012;
            }
            Chapter::TenWinters => {
                env.sun_color = Vec3::new(0.70, 0.78, 0.95);
                env.fog_color = Vec3::new(0.45, 0.55, 0.70);
                env.sky_top = Vec3::new(0.10, 0.22, 0.45);
                env.sky_horizon = Vec3::new(0.55, 0.68, 0.85);
                env.snow_amount = 1.0;
                env.stars = 0.15;
                env.wind_strength = 0.75;
            }
            Chapter::BoatBuilding => {
                env.sun_color = Vec3::new(1.0, 0.78, 0.55);
                env.fog_color = Vec3::new(0.72, 0.72, 0.78);
                env.sky_top = Vec3::new(0.12, 0.30, 0.60);
                env.sky_horizon = Vec3::new(0.90, 0.72, 0.55);
                env.cloud_cover = 0.4;
                env.wind_strength = 0.7;
            }
            Chapter::Voyage69 => {
                env.sun_color = Vec3::new(0.85, 0.85, 1.0);
                env.fog_color = Vec3::new(0.35, 0.45, 0.60);
                env.sky_top = Vec3::new(0.05, 0.12, 0.30);
                env.sky_horizon = Vec3::new(0.40, 0.55, 0.75);
                env.storminess = 0.8;
                env.stars = 0.55;
                env.aurora = 0.8;
                env.wind_strength = 1.0;
                env.water_deep = Vec3::new(0.02, 0.08, 0.18);
                env.water_shallow = Vec3::new(0.05, 0.25, 0.35);
            }
            Chapter::GanjaLand => {
                env.sun_color = Vec3::new(1.0, 0.95, 0.80);
                env.fog_color = Vec3::new(0.75, 0.88, 0.85);
                env.sky_top = Vec3::new(0.12, 0.45, 0.75);
                env.sky_horizon = Vec3::new(0.85, 0.95, 0.85);
                env.cloud_cover = 0.25;
                env.wind_strength = 0.45;
                env.water_shallow = Vec3::new(0.10, 0.50, 0.55);
            }
        }
        env
    }

    fn chapter_objective(
        &self,
        chapter: Chapter,
        timber: usize,
        harvest: usize,
        _boss: bool,
    ) -> String {
        match chapter {
            Chapter::Childhood => "Find Rohit and speak with him.".to_string(),
            Chapter::ArnalaRaid => "Survive the raid.".to_string(),
            Chapter::TenWinters => "Survive the duels.".to_string(),
            Chapter::BoatBuilding => format!("Gather 6 lengths of timber ({}/6).", timber),
            Chapter::Voyage69 => "Sail 69 days to Ganja Land.".to_string(),
            Chapter::GanjaLand => format!("Till and harvest 4 plots ({}/4).", harvest),
        }
    }

    fn update_particles(&mut self, dt: f32) {
        for p in &mut self.fx_particles {
            p.life -= dt;
            p.vel.y -= p.gravity * dt;
            p.pos += p.vel * dt;
            if p.pos.y < 0.0 {
                p.pos.y = 0.0;
                p.vel.y *= -0.3;
            }
        }
        self.fx_particles.retain(|p| p.life > 0.0);

        // Ambient particles by chapter.
        if self.chapter == Chapter::TenWinters && self.fx_particles.len() < 160 {
            for _ in 0..4 {
                let pos = Vec3::new(
                    self.camera.focus.x + (self.rng.next_f32() - 0.5) * 40.0,
                    self.camera.focus.y + 8.0,
                    self.camera.focus.z + (self.rng.next_f32() - 0.5) * 40.0,
                );
                self.fx_particles.push(FxParticle {
                    pos,
                    vel: Vec3::new(
                        (self.rng.next_f32() - 0.5) * 0.7,
                        -2.5 - self.rng.next_f32() * 1.5,
                        (self.rng.next_f32() - 0.5) * 0.7,
                    ),
                    life: 6.0,
                    max_life: 6.0,
                    size: 0.10,
                    color: Vec4::new(0.95, 0.98, 1.0, 0.8),
                    gravity: 0.0,
                });
            }
        }

        if self.chapter == Chapter::ArnalaRaid && self.fx_particles.len() < 220 {
            for _ in 0..3 {
                let pos = Vec3::new(
                    self.camera.focus.x + (self.rng.next_f32() - 0.5) * 30.0,
                    self.camera.focus.y + 1.0,
                    self.camera.focus.z + (self.rng.next_f32() - 0.5) * 30.0,
                );
                self.fx_particles.push(FxParticle {
                    pos,
                    vel: Vec3::new(
                        (self.rng.next_f32() - 0.5) * 0.6,
                        1.0 + self.rng.next_f32() * 1.2,
                        (self.rng.next_f32() - 0.5) * 0.6,
                    ),
                    life: 2.0,
                    max_life: 2.0,
                    size: 0.16,
                    color: Vec4::new(1.0, 0.55, 0.20, 0.8),
                    gravity: -0.2,
                });
            }
        }

        if self.chapter == Chapter::Voyage69 && self.fx_particles.len() < 140 {
            for _ in 0..3 {
                let pos = Vec3::new(
                    (self.rng.next_f32() - 0.5) * 20.0,
                    0.1,
                    (self.rng.next_f32() - 0.5) * 20.0,
                );
                self.fx_particles.push(FxParticle {
                    pos,
                    vel: Vec3::new(
                        (self.rng.next_f32() - 0.5) * 1.5,
                        0.4 + self.rng.next_f32() * 0.8,
                        (self.rng.next_f32() - 0.5) * 1.5,
                    ),
                    life: 1.2,
                    max_life: 1.2,
                    size: 0.14,
                    color: Vec4::new(0.85, 0.95, 1.0, 0.7),
                    gravity: 0.8,
                });
            }
        }

        self.particles.clear();
        self.particles.reserve(self.fx_particles.len());
        for p in &self.fx_particles {
            let alpha = (p.life / p.max_life).clamp(0.0, 1.0);
            self.particles.push(Particle {
                position: p.pos,
                size: p.size,
                color: Vec4::new(p.color.x, p.color.y, p.color.z, p.color.w * alpha),
            });
        }
    }

    fn spawn_burst(&mut self, pos: Vec3, count: usize, color: Vec4) {
        for _ in 0..count {
            let dir = Vec3::new(
                self.rng.next_f32() - 0.5,
                self.rng.next_f32() * 0.8,
                self.rng.next_f32() - 0.5,
            )
            .normalize_or_zero();
            let speed = 1.5 + self.rng.next_f32() * 3.0;
            self.fx_particles.push(FxParticle {
                pos,
                vel: dir * speed,
                life: 0.4,
                max_life: 0.4,
                size: 0.12,
                color,
                gravity: 3.0,
            });
        }
    }

    fn build_scene_items(&mut self) {
        self.scene_items.clear();
        self.lights.clear();

        // Props
        let props = self.props.clone();
        for prop in props {
            let transform = Mat4::from_rotation_translation(
                Quat::from_rotation_y(prop.yaw),
                prop.pos,
            ) * Mat4::from_scale(Vec3::splat(prop.scale));
            let mut item = SceneItem::new(prop.kind, transform);
            item.tint = prop.tint;
            self.scene_items.push(item);
            if matches!(
                prop.kind,
                MeshKind::Campfire | MeshKind::Brazier | MeshKind::BurningLonghouse
            ) {
                let color = match prop.kind {
                    MeshKind::BurningLonghouse => Vec3::new(1.2, 0.45, 0.15),
                    _ => Vec3::new(1.0, 0.55, 0.20),
                };
                self.lights.push(Light {
                    position: prop.pos + Vec3::Y,
                    radius: 14.0,
                    color,
                    intensity: 1.0,
                });
            }
        }

        // NPCs
        let npcs = self.npcs.clone();
        for npc in npcs {
            let (hair, body_scale, tunic, cloak, weapon) = match npc.kind {
                NpcKind::Rohit => (
                    HairStyle::Rohit,
                    1.0,
                    Vec4::new(0.45, 0.35, 0.25, 1.0),
                    Some(Vec4::new(0.30, 0.25, 0.20, 1.0)),
                    Some(MeshKind::Longsword),
                ),
                NpcKind::Shlok => (
                    HairStyle::ShlokParmar,
                    1.0,
                    Vec4::new(0.75, 0.45, 0.55, 1.0),
                    Some(Vec4::new(0.55, 0.30, 0.40, 1.0)),
                    None,
                ),
                NpcKind::Raj => (
                    HairStyle::Raj,
                    0.75,
                    Vec4::new(0.45, 0.60, 0.75, 1.0),
                    None,
                    None,
                ),
                NpcKind::Sangitha => (
                    HairStyle::SangithaGracious,
                    0.75,
                    Vec4::new(0.75, 0.55, 0.35, 1.0),
                    None,
                    None,
                ),
            };
            self.push_character(
                npc.pos,
                npc.yaw,
                hair,
                body_scale,
                tunic,
                cloak,
                weapon,
                None,
                npc.walk_anim,
                0.0,
            );
        }

        // Player
        let weapon = if self.player.is_child {
            MeshKind::PracticeSword
        } else {
            MeshKind::Longsword
        };
        self.push_character(
            self.player.pos,
            self.player.yaw,
            if self.player.is_child {
                HairStyle::SurajBoy
            } else {
                HairStyle::SurajPeace
            },
            1.0,
            Vec4::new(0.35, 0.45, 0.60, 1.0),
            Some(Vec4::new(0.25, 0.30, 0.45, 1.0)),
            Some(weapon),
            None,
            self.player.walk_anim,
            self.player.flash,
        );

        // Enemies
        let enemies = self.enemies.clone();
        for enemy in enemies {
            let (hair, tunic, cloak, weapon) = match enemy.kind {
                EnemyKind::Raider | EnemyKind::Berserker => (
                    HairStyle::SurajWarrior,
                    Vec4::new(0.35, 0.30, 0.25, 1.0),
                    Some(Vec4::new(0.25, 0.20, 0.18, 1.0)),
                    MeshKind::Longsword,
                ),
                EnemyKind::Vardhan => (
                    HairStyle::Vardhan,
                    Vec4::new(0.25, 0.25, 0.30, 1.0),
                    Some(Vec4::new(0.15, 0.15, 0.20, 1.0)),
                    MeshKind::Longsword,
                ),
            };
            self.push_character(
                enemy.pos,
                enemy.yaw,
                hair,
                1.0,
                tunic,
                cloak,
                Some(weapon),
                Some(MeshKind::VikingShield),
                enemy.walk_anim,
                enemy.flash,
            );
        }

        // Plots
        let plots = self.plots.clone();
        for plot in plots {
            let mesh = match plot.stage {
                CropStage::Unworked => MeshKind::GrassTuft,
                CropStage::Tilled => MeshKind::CropStage0,
                CropStage::Planted => MeshKind::CropStage1,
                CropStage::Growing => {
                    if plot.growth > 0.7 {
                        MeshKind::CropStage3
                    } else {
                        MeshKind::CropStage2
                    }
                }
                CropStage::Ready => MeshKind::CropStage3,
            };
            let transform = Mat4::from_translation(plot.pos);
            self.scene_items.push(SceneItem::new(mesh, transform));
        }

        // Obstacles
        let obstacles = self.obstacles.clone();
        for obstacle in obstacles {
            let transform = Mat4::from_rotation_translation(
                Quat::from_rotation_y(obstacle.yaw),
                obstacle.pos,
            ) * Mat4::from_scale(Vec3::splat(obstacle.scale));
            self.scene_items.push(SceneItem::new(obstacle.kind, transform));
        }

        // Interaction marker
        if let Some(marker) = self.interact_marker {
            let transform = Mat4::from_translation(marker) * Mat4::from_scale(Vec3::splat(0.12));
            let mut item = SceneItem::new(MeshKind::Brazier, transform);
            item.tint = Vec4::new(1.0, 0.85, 0.35, 1.0);
            self.scene_items.push(item);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_character(
        &mut self,
        pos: Vec3,
        yaw: f32,
        hair: HairStyle,
        body_scale: f32,
        tunic: Vec4,
        cloak: Option<Vec4>,
        weapon: Option<MeshKind>,
        shield: Option<MeshKind>,
        walk_anim: f32,
        flash: f32,
    ) {
        let base = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), pos)
            * Mat4::from_scale(Vec3::splat(body_scale));
        let tint = if flash > 0.01 {
            Vec4::new(1.0, 0.3, 0.25, flash.clamp(0.0, 1.0))
        } else {
            Vec4::ZERO
        };

        let torso = base * Mat4::from_translation(Vec3::new(0.0, 0.8, 0.0));
        let head = base * Mat4::from_translation(Vec3::new(0.0, 1.72, 0.0));
        let hair_transform = head;
        let left_leg = base
            * Mat4::from_translation(Vec3::new(-0.18, 0.8, 0.0))
            * Mat4::from_rotation_x((walk_anim * 0.7).sin() * 0.35);
        let right_leg = base
            * Mat4::from_translation(Vec3::new(0.18, 0.8, 0.0))
            * Mat4::from_rotation_x(-(walk_anim * 0.7).sin() * 0.35);
        let left_arm = base
            * Mat4::from_translation(Vec3::new(-0.34, 1.35, 0.0))
            * Mat4::from_rotation_x(-(walk_anim * 0.7).sin() * 0.45);
        let right_arm = base
            * Mat4::from_translation(Vec3::new(0.34, 1.35, 0.0))
            * Mat4::from_rotation_x((walk_anim * 0.7).sin() * 0.45);

        self.push_part(MeshKind::CharTorso, torso, tunic, tint, 0.018);
        self.push_part(MeshKind::CharHead, head, Vec4::ONE, Vec4::ZERO, 0.018);
        self.push_part(MeshKind::CharHair(hair), hair_transform, Vec4::ONE, tint, 0.018);
        self.push_part(MeshKind::CharLimb, left_leg, tunic, tint, 0.018);
        self.push_part(MeshKind::CharLimb, right_leg, tunic, tint, 0.018);
        self.push_part(MeshKind::CharLimb, left_arm, tunic, tint, 0.018);
        self.push_part(MeshKind::CharLimb, right_arm, tunic, tint, 0.018);

        if let Some(cloak) = cloak {
            let cloak_transform = base * Mat4::from_translation(Vec3::new(0.0, 1.15, -0.15));
            self.push_part(MeshKind::CharCloak, cloak_transform, cloak, tint, 0.018);
        }

        if let Some(weapon) = weapon {
            let hand = base
                * Mat4::from_translation(Vec3::new(0.4, 1.35, 0.1))
                * Mat4::from_rotation_y(PI * 0.5);
            self.push_part(weapon, hand, Vec4::ONE, Vec4::ZERO, 0.014);
        }
        if let Some(shield) = shield {
            let hand = base
                * Mat4::from_translation(Vec3::new(-0.45, 1.1, 0.05))
                * Mat4::from_rotation_z(PI * 0.5);
            self.push_part(shield, hand, Vec4::ONE, Vec4::ZERO, 0.014);
        }
    }

    fn push_part(
        &mut self,
        kind: MeshKind,
        transform: Mat4,
        tint: Vec4,
        flash_tint: Vec4,
        outline: f32,
    ) {
        let mut item = SceneItem::new(kind, transform);
        item.tint = tint;
        item.flash = flash_tint.w;
        item.outline = outline;
        self.scene_items.push(item);
    }
}

#[derive(Clone)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_f32(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as f32) / (u32::MAX as f32)
    }
}

