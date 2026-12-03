use crate::engine::text_ui::{FontFace, UiSystem};
use crate::game::{Game, Mode};
use crate::story::Chapter;

pub struct Canvas<'a> {
    ui: &'a mut UiSystem,
    scale: f32,
    width: f32,
    height: f32,
}

impl<'a> Canvas<'a> {
    fn new(ui: &'a mut UiSystem, width: f32, height: f32) -> Self {
        let scale = (width / 1280.0).min(height / 720.0).max(0.65);
        Self {
            ui,
            scale,
            width,
            height,
        }
    }

    fn sx(&self, x: f32) -> f32 {
        x * self.scale
    }

    fn sy(&self, y: f32) -> f32 {
        y * self.scale
    }

    fn sw(&self, w: f32) -> f32 {
        w * self.scale
    }

    fn sh(&self, h: f32) -> f32 {
        h * self.scale
    }

    fn panel(&mut self, x: f32, y: f32, w: f32, h: f32, bg: [f32; 4], border: [f32; 4]) {
        self.ui.panel_vinland(self.sx(x), self.sy(y), self.sw(w), self.sh(h), bg, border);
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
        self.ui.fill_rect(self.sx(x), self.sy(y), self.sw(w), self.sh(h), color);
    }

    fn text(
        &mut self,
        face: FontFace,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        color: [f32; 4],
    ) {
        self.ui
            .text(face, text, self.sx(x), self.sy(y), self.sx(size), color);
    }

    fn text_centered(
        &mut self,
        face: FontFace,
        text: &str,
        cx: f32,
        y: f32,
        size: f32,
        color: [f32; 4],
    ) {
        self.ui.text_centered(
            face,
            text,
            self.sx(cx),
            self.sy(y),
            self.sx(size),
            color,
        );
    }

    fn text_wrapped(
        &mut self,
        face: FontFace,
        text: &str,
        x: f32,
        y: f32,
        max_w: f32,
        size: f32,
        line_spacing: f32,
        color: [f32; 4],
    ) -> f32 {
        self.ui.text_wrapped(
            face,
            text,
            self.sx(x),
            self.sy(y),
            self.sw(max_w),
            self.sx(size),
            line_spacing,
            color,
        )
    }

    fn bar(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        ratio: f32,
        fill: [f32; 4],
        bg: [f32; 4],
        border: [f32; 4],
    ) {
        self.ui.progress_bar(
            self.sx(x),
            self.sy(y),
            self.sw(w),
            self.sh(h),
            ratio,
            fill,
            bg,
            border,
        );
    }

    fn portrait(&mut self, x: f32, y: f32, size: f32, color: [f32; 4]) {
        self.ui
            .portrait_badge(self.sx(x), self.sy(y), self.sw(size), color);
    }
}

pub fn draw_game_ui(game: &mut Game, ui: &mut UiSystem) {
    let mut canvas = Canvas::new(ui, game.screen_w, game.screen_h);

    match game.mode {
        Mode::Title => draw_title(game, &mut canvas),
        Mode::Controls => draw_controls(&mut canvas),
        Mode::Playing => draw_playing(game, &mut canvas),
        Mode::Paused => {
            draw_playing(game, &mut canvas);
            draw_pause(game, &mut canvas);
        }
        Mode::GameOver => {
            draw_playing(game, &mut canvas);
            draw_game_over(game, &mut canvas);
        }
        Mode::Ending => {
            draw_playing(game, &mut canvas);
            draw_ending(game, &mut canvas);
        }
    }

    if game.damage_flash > 0.0 {
        let alpha = game.damage_flash * 0.35;
        canvas.rect(0.0, 0.0, 1280.0, 720.0, [0.7, 0.05, 0.05, alpha]);
    }

    if game.fade_in < 1.0 {
        let alpha = (1.0 - game.fade_in).clamp(0.0, 1.0);
        canvas.rect(0.0, 0.0, 1280.0, 720.0, [0.0, 0.0, 0.0, alpha]);
    }
}

fn canvas_scale(w: f32, h: f32) -> f32 {
    (w / 1280.0).min(h / 720.0).max(0.65)
}

fn draw_title(game: &mut Game, c: &mut Canvas) {
    let bg = [0.04, 0.04, 0.06, 0.82];
    let border = [0.85, 0.68, 0.30, 0.95];
    c.panel(90.0, 90.0, 520.0, 520.0, bg, border);
    c.text_centered(
        FontFace::Serif,
        "GANJA LAND SAGA",
        350.0,
        150.0,
        44.0,
        [0.95, 0.80, 0.35, 1.0],
    );
    c.text_centered(
        FontFace::Sans,
        "A saga of revenge, peace, and a new island.",
        350.0,
        210.0,
        18.0,
        [0.85, 0.85, 0.85, 1.0],
    );

    let options = ["Begin the saga", "Controls", "Quit"];
    for (index, option) in options.iter().enumerate() {
        let selected = index == game.title_index;
        let color = if selected {
            [0.98, 0.82, 0.40, 1.0]
        } else {
            [0.70, 0.70, 0.70, 1.0]
        };
        c.text_centered(FontFace::Serif, option, 350.0, 290.0 + index as f32 * 60.0, 26.0, color);
        if selected {
            c.text_centered(FontFace::Sans, "▸", 250.0, 290.0 + index as f32 * 60.0, 22.0, color);
        }
    }

    c.text_centered(
        FontFace::Sans,
        "Up/Down select • Enter/E confirm",
        350.0,
        520.0,
        16.0,
        [0.65, 0.65, 0.65, 1.0],
    );
}

fn draw_controls(c: &mut Canvas) {
    let bg = [0.04, 0.04, 0.06, 0.88];
    let border = [0.85, 0.68, 0.30, 0.95];
    c.panel(100.0, 70.0, 1080.0, 580.0, bg, border);
    c.text_centered(
        FontFace::Serif,
        "CONTROLS",
        640.0,
        110.0,
        32.0,
        [0.95, 0.80, 0.35, 1.0],
    );

    let rows = [
        ("Move", "W A S D / Arrow keys"),
        ("Sprint", "Left Shift"),
        ("Attack", "J / Left Mouse"),
        ("Dodge", "Space"),
        ("Interact", "E"),
        ("Camera", "Mouse"),
        ("Pause", "Escape"),
        ("Mute", "M"),
        ("Confirm / Advance dialogue", "E / Enter / Space"),
    ];
    for (index, (action, key)) in rows.iter().enumerate() {
        let y = 170.0 + index as f32 * 52.0;
        c.text(FontFace::Sans, action, 150.0, y, 22.0, [0.9, 0.9, 0.9, 1.0]);
        c.text(FontFace::Sans, key, 620.0, y, 22.0, [0.70, 0.70, 0.70, 1.0]);
    }

    c.text_centered(
        FontFace::Sans,
        "E / Enter / Escape to return",
        640.0,
        610.0,
        18.0,
        [0.65, 0.65, 0.65, 1.0],
    );
}

fn draw_playing(game: &mut Game, c: &mut Canvas) {
    if game.chapter_title_timer < 3.5 {
        let alpha = (game.chapter_title_timer.min(1.0) * (3.5 - game.chapter_title_timer).min(1.0))
            .clamp(0.0, 1.0);
        c.text_centered(
            FontFace::Serif,
            game.chapter.title(),
            640.0,
            110.0,
            34.0,
            [0.95, 0.82, 0.40, alpha],
        );
        c.text_centered(
            FontFace::Sans,
            game.chapter.subtitle(),
            640.0,
            160.0,
            18.0,
            [0.85, 0.85, 0.85, alpha],
        );
    }

    // Objective
    c.panel(30.0, 30.0, 430.0, 96.0, [0.04, 0.04, 0.06, 0.70], [0.75, 0.60, 0.25, 0.8]);
    c.text(FontFace::Sans, "OBJECTIVE", 50.0, 48.0, 16.0, [0.90, 0.78, 0.45, 1.0]);
    c.text_wrapped(
        FontFace::Sans,
        &game.objective,
        50.0,
        76.0,
        390.0,
        20.0,
        1.2,
        [0.92, 0.92, 0.92, 1.0],
    );

    // Player vitals
    let hp_ratio = game.player.hp / game.player.max_hp.max(1.0);
    let stamina_ratio = game.player.stamina / game.player.max_stamina.max(1.0);
    c.panel(30.0, 600.0, 330.0, 82.0, [0.04, 0.04, 0.06, 0.70], [0.75, 0.60, 0.25, 0.8]);
    c.text(FontFace::Sans, "SURAJ", 50.0, 618.0, 18.0, [0.90, 0.90, 0.90, 1.0]);
    c.bar(
        50.0,
        644.0,
        260.0,
        14.0,
        hp_ratio,
        [0.85, 0.25, 0.25, 1.0],
        [0.15, 0.15, 0.15, 1.0],
        [0.8, 0.8, 0.8, 0.8],
    );
    c.bar(
        50.0,
        662.0,
        260.0,
        10.0,
        stamina_ratio,
        [0.25, 0.70, 0.85, 1.0],
        [0.15, 0.15, 0.15, 1.0],
        [0.8, 0.8, 0.8, 0.8],
    );

    // Chapter-specific counters
    let mut counter = String::new();
    match game.chapter {
        Chapter::BoatBuilding => counter = format!("Timber {}/6", game.timber_collected),
        Chapter::Voyage69 => {
            counter = format!("Day {} / 69   Hull {:.0}%", game.voyage_day, game.hull);
        }
        Chapter::GanjaLand => counter = format!("Harvest {}/4", game.harvest_count),
        _ => {}
    }
    if !counter.is_empty() {
        c.panel(1020.0, 30.0, 230.0, 70.0, [0.04, 0.04, 0.06, 0.70], [0.75, 0.60, 0.25, 0.8]);
        c.text(FontFace::Sans, &counter, 1040.0, 55.0, 20.0, [0.92, 0.92, 0.92, 1.0]);
    }

    // Interact prompt
    if let Some(prompt) = &game.interact_prompt {
        c.panel(430.0, 590.0, 420.0, 70.0, [0.04, 0.04, 0.06, 0.80], [0.85, 0.68, 0.30, 0.9]);
        c.text_centered(FontFace::Sans, "E", 470.0, 610.0, 22.0, [0.95, 0.80, 0.35, 1.0]);
        c.text(FontFace::Sans, prompt, 500.0, 610.0, 20.0, [0.92, 0.92, 0.92, 1.0]);
    }

    // Dialogue
    if let Some(dialogue) = &game.dialogue {
        let line = &dialogue.lines[dialogue.index];
        let visible: String = line.text.chars().take(dialogue.visible_chars).collect();
        c.panel(150.0, 520.0, 980.0, 160.0, [0.04, 0.04, 0.06, 0.85], [0.85, 0.68, 0.30, 0.95]);
        c.portrait(180.0, 550.0, 90.0, line.color);
        c.text(FontFace::Serif, line.speaker, 290.0, 550.0, 24.0, [0.95, 0.80, 0.35, 1.0]);
        c.text_wrapped(FontFace::Sans, &visible, 290.0, 585.0, 800.0, 20.0, 1.2, [0.92, 0.92, 0.92, 1.0]);
        c.text_centered(FontFace::Sans, "E / Enter / Space", 640.0, 650.0, 16.0, [0.70, 0.70, 0.70, 1.0]);
    }

    // Boss health
    if let Some(index) = game.current_boss {
        if let Some(enemy) = game.enemies.get(index) {
            if enemy.state != crate::game::EnemyState::Dead {
                let ratio = enemy.hp / enemy.max_hp.max(1.0);
                c.panel(390.0, 30.0, 500.0, 70.0, [0.04, 0.04, 0.06, 0.70], [0.85, 0.30, 0.25, 0.9]);
                c.text(FontFace::Sans, "VARDHAN", 420.0, 50.0, 20.0, [0.95, 0.60, 0.45, 1.0]);
                c.bar(420.0, 75.0, 440.0, 12.0, ratio, [0.85, 0.25, 0.20, 1.0], [0.15, 0.15, 0.15, 1.0], [0.8, 0.8, 0.8, 0.8]);
            }
        }
    }
}

fn draw_pause(game: &mut Game, c: &mut Canvas) {
    let bg = [0.04, 0.04, 0.06, 0.85];
    let border = [0.85, 0.68, 0.30, 0.95];
    c.panel(430.0, 210.0, 420.0, 300.0, bg, border);
    c.text_centered(FontFace::Serif, "PAUSED", 640.0, 250.0, 30.0, [0.95, 0.80, 0.35, 1.0]);
    let options = ["Resume", "Restart chapter", "Return to title"];
    for (index, option) in options.iter().enumerate() {
        let selected = index == game.pause_index;
        let color = if selected {
            [0.98, 0.82, 0.40, 1.0]
        } else {
            [0.70, 0.70, 0.70, 1.0]
        };
        c.text_centered(FontFace::Serif, option, 640.0, 320.0 + index as f32 * 55.0, 24.0, color);
        if selected {
            c.text_centered(FontFace::Sans, "▸", 520.0, 320.0 + index as f32 * 55.0, 20.0, color);
        }
    }
}

fn draw_game_over(game: &mut Game, c: &mut Canvas) {
    let bg = [0.06, 0.03, 0.03, 0.88];
    let border = [0.85, 0.25, 0.20, 0.95];
    c.panel(320.0, 220.0, 640.0, 260.0, bg, border);
    c.text_centered(FontFace::Serif, "THE SAGA FADES", 640.0, 260.0, 34.0, [0.95, 0.45, 0.35, 1.0]);
    c.text_wrapped(
        FontFace::Sans,
        &game.game_over_reason,
        380.0,
        320.0,
        520.0,
        22.0,
        1.2,
        [0.90, 0.90, 0.90, 1.0],
    );
    c.text_centered(FontFace::Sans, "R / Enter to try again", 640.0, 430.0, 18.0, [0.75, 0.75, 0.75, 1.0]);
}

fn draw_ending(game: &mut Game, c: &mut Canvas) {
    if game.ending_free_roam {
        c.text_centered(
            FontFace::Sans,
            "Free roam — live peacefully on Ganja Land.",
            640.0,
            620.0,
            20.0,
            [0.85, 0.85, 0.85, 1.0],
        );
        return;
    }
    let bg = [0.04, 0.06, 0.04, 0.88];
    let border = [0.55, 0.85, 0.45, 0.95];
    c.panel(280.0, 180.0, 720.0, 320.0, bg, border);
    c.text_centered(FontFace::Serif, "A LAND WITHOUT WAR", 640.0, 220.0, 32.0, [0.65, 0.95, 0.55, 1.0]);
    c.text_wrapped(
        FontFace::Sans,
        crate::story::story_summary(),
        340.0,
        280.0,
        600.0,
        22.0,
        1.2,
        [0.90, 0.90, 0.90, 1.0],
    );
    c.text_centered(FontFace::Sans, "Enter to stay in Ganja Land", 640.0, 440.0, 18.0, [0.75, 0.75, 0.75, 1.0]);
}
