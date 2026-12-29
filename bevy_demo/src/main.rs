#![cfg_attr(windows, windows_subsystem = "windows")]

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

const GRID_WIDTH: i32 = 30;
const GRID_HEIGHT: i32 = 20;
const CELL_SIZE: f32 = 34.0;
const MAX_LEVEL: u32 = 5;
const MIN_SNAKE_LENGTH: usize = 2;

#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
enum Difficulty {
    Easy,
    #[default]
    Normal,
    Hard,
}

impl Difficulty {
    fn label(self) -> &'static str {
        match self {
            Self::Easy => "简单",
            Self::Normal => "普通",
            Self::Hard => "困难",
        }
    }

    fn base_interval(self) -> f32 {
        match self {
            Self::Easy => 0.18,
            Self::Normal => 0.13,
            Self::Hard => 0.09,
        }
    }

    fn level_acceleration(self) -> f32 {
        match self {
            Self::Easy => 0.008,
            Self::Normal => 0.006,
            Self::Hard => 0.005,
        }
    }

    fn score_multiplier(self) -> u32 {
        match self {
            Self::Easy => 1,
            Self::Normal => 2,
            Self::Hard => 3,
        }
    }
}

fn menu_actions(state: GameState) -> Vec<MenuAction> {
    match state {
        GameState::Menu => vec![
            MenuAction::Continue,
            MenuAction::NewGame,
            MenuAction::Difficulty,
            MenuAction::Level,
            MenuAction::Exit,
        ],
        GameState::Paused => vec![
            MenuAction::Resume,
            MenuAction::Restart,
            MenuAction::MainMenu,
            MenuAction::Exit,
        ],
        GameState::LevelComplete => vec![
            MenuAction::Next,
            MenuAction::Replay,
            MenuAction::MainMenu,
        ],
        GameState::GameOver => vec![
            MenuAction::Retry,
            MenuAction::NewGame,
            MenuAction::MainMenu,
            MenuAction::Exit,
        ],
        GameState::Victory => vec![
            MenuAction::Replay,
            MenuAction::NewGame,
            MenuAction::MainMenu,
            MenuAction::Exit,
        ],
        GameState::Playing => Vec::new(),
    }
}

fn menu_action_label(action: MenuAction, game: &Game, profile: &Profile) -> String {
    match action {
        MenuAction::Continue => "继续存档".into(),
        MenuAction::NewGame => "新开一局".into(),
        MenuAction::Difficulty => format!("难度：{}", game.difficulty.label()),
        MenuAction::Level => format!("关卡：{}/{}", game.level, profile.unlocked_level),
        MenuAction::Exit => "退出游戏".into(),
        MenuAction::Resume => "继续游戏".into(),
        MenuAction::Restart => "重开本局".into(),
        MenuAction::Next => "下一关".into(),
        MenuAction::Retry => "重试本关".into(),
        MenuAction::Replay => "重玩本关".into(),
        MenuAction::MainMenu => "主菜单".into(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FoodKind {
    Grow,
    Bonus,
    Shrink,
}

impl FoodKind {
    fn color(self) -> Color {
        match self {
            Self::Grow => Color::srgb(0.2, 0.9, 0.35),
            Self::Bonus => Color::srgb(1.0, 0.8, 0.2),
            Self::Shrink => Color::srgb(0.75, 0.35, 0.95),
        }
    }

    fn points(self) -> u32 {
        match self {
            Self::Grow => 10,
            Self::Bonus => 30,
            Self::Shrink => 5,
        }
    }

    fn length_delta(self) -> i32 {
        match self {
            Self::Grow => 1,
            Self::Bonus => 2,
            Self::Shrink => -1,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GameState {
    Menu,
    Playing,
    Paused,
    LevelComplete,
    GameOver,
    Victory,
}

#[derive(Component)]
struct GridPosition(IVec2);

#[derive(Component)]
struct SnakeSegment;

#[derive(Component)]
struct FoodItem {
    kind: FoodKind,
}

#[derive(Component)]
struct Obstacle;

#[derive(Component)]
struct HudText;

#[derive(Component)]
struct MenuRoot;

#[derive(Component)]
struct MenuSubtitleText;

#[derive(Component)]
struct MenuButtonNode {
    index: usize,
}

#[derive(Component)]
struct MenuButtonText {
    index: usize,
}

#[derive(Resource)]
struct MenuSelection {
    index: usize,
    last_state: GameState,
}

impl Default for MenuSelection {
    fn default() -> Self {
        Self {
            index: 0,
            last_state: GameState::Menu,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MenuAction {
    Continue,
    NewGame,
    Difficulty,
    Level,
    Exit,
    Resume,
    Restart,
    Next,
    Retry,
    Replay,
    MainMenu,
}

#[derive(Resource, Clone)]
struct SnakeVisuals {
    head_mesh: Handle<Mesh>,
    body_mesh: Handle<Mesh>,
    tail_mesh: Handle<Mesh>,
    head_material: Handle<ColorMaterial>,
    body_materials: Vec<Handle<ColorMaterial>>,
}

#[derive(Resource, Serialize, Deserialize)]
#[serde(default)]
struct Profile {
    save_version: u32,
    selected_difficulty: Difficulty,
    current_level: u32,
    unlocked_level: u32,
    best_easy: u32,
    best_normal: u32,
    best_hard: u32,
    total_food: u32,
    games_played: u32,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            save_version: 1,
            selected_difficulty: Difficulty::Normal,
            current_level: 1,
            unlocked_level: 1,
            best_easy: 0,
            best_normal: 0,
            best_hard: 0,
            total_food: 0,
            games_played: 0,
        }
    }
}

impl Profile {
    fn path() -> Option<PathBuf> {
        dirs::data_local_dir().map(|dir| {
            dir.join("hello_rust")
                .join("bevy_snake")
                .join("save.json")
        })
    }

    fn load() -> Self {
        let Some(path) = Self::path() else {
            return Self::default();
        };

        match fs::read_to_string(&path) {
            Ok(content) => serde_json::from_str(&content).unwrap_or_else(|error| {
                eprintln!("Failed to parse save file {}: {error}", path.display());
                Self::default()
            }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(error) => {
                eprintln!("Failed to read save file {}: {error}", path.display());
                Self::default()
            }
        }
    }

    fn save(&self) {
        let Some(path) = Self::path() else {
            eprintln!("No local data directory is available; save skipped.");
            return;
        };

        if let Some(parent) = path.parent() {
            if let Err(error) = fs::create_dir_all(parent) {
                eprintln!(
                    "Failed to create save directory {}: {error}",
                    parent.display()
                );
                return;
            }
        }

        if let Err(error) = write_save_file(&path, self) {
            eprintln!("Failed to write save file {}: {error}", path.display());
        }
    }

    fn best_score(&self, difficulty: Difficulty) -> u32 {
        match difficulty {
            Difficulty::Easy => self.best_easy,
            Difficulty::Normal => self.best_normal,
            Difficulty::Hard => self.best_hard,
        }
    }

    fn record_best_score(&mut self, difficulty: Difficulty, score: u32) {
        match difficulty {
            Difficulty::Easy => self.best_easy = self.best_easy.max(score),
            Difficulty::Normal => self.best_normal = self.best_normal.max(score),
            Difficulty::Hard => self.best_hard = self.best_hard.max(score),
        }
    }
}

fn write_save_file(path: &Path, profile: &Profile) -> std::io::Result<()> {
    let content = serde_json::to_string_pretty(profile).map_err(|error| {
        std::io::Error::new(std::io::ErrorKind::InvalidData, error.to_string())
    })?;
    fs::write(path, content)
}

#[derive(Resource)]
struct Game {
    state: GameState,
    difficulty: Difficulty,
    level: u32,
    level_score: u32,
    total_score: u32,
    move_timer: f32,
    direction: IVec2,
    pending_direction: IVec2,
    body: Vec<IVec2>,
    food_spawn_count: u32,
    rng_state: u32,
    needs_sync: bool,
}

impl Game {
    fn new(difficulty: Difficulty, level: u32) -> Self {
        Self {
            state: GameState::Menu,
            difficulty,
            level,
            level_score: 0,
            total_score: 0,
            move_timer: 0.0,
            direction: IVec2::new(1, 0),
            pending_direction: IVec2::new(1, 0),
            body: initial_snake_body(),
            food_spawn_count: 0,
            rng_state: 0x9d2c5a0f,
            needs_sync: false,
        }
    }

    fn reset_level(&mut self) {
        self.level_score = 0;
        self.move_timer = 0.0;
        self.direction = IVec2::new(1, 0);
        self.pending_direction = IVec2::new(1, 0);
        self.body = initial_snake_body();
        self.needs_sync = true;
    }

    fn move_interval(&self) -> f32 {
        (self.difficulty.base_interval()
            - (self.level - 1) as f32 * self.difficulty.level_acceleration())
        .max(0.05)
    }

    fn level_target(&self) -> u32 {
        100 + (self.level - 1) * 50
    }

    fn next_food_kind(&mut self) -> FoodKind {
        self.food_spawn_count = self.food_spawn_count.wrapping_add(1);
        if self.food_spawn_count % 7 == 0 {
            FoodKind::Shrink
        } else if self.food_spawn_count % 5 == 0 {
            FoodKind::Bonus
        } else {
            FoodKind::Grow
        }
    }

    fn random_free_position(&mut self, occupied: &HashSet<IVec2>) -> IVec2 {
        for _ in 0..512 {
            self.rng_state = self
                .rng_state
                .wrapping_mul(1_103_515_245)
                .wrapping_add(12_345);
            let x = (self.rng_state % GRID_WIDTH as u32) as i32;
            let y = ((self.rng_state / GRID_WIDTH as u32) % GRID_HEIGHT as u32) as i32;
            let position = IVec2::new(x, y);
            if !occupied.contains(&position) {
                return position;
            }
        }

        (0..GRID_WIDTH)
            .flat_map(|x| (0..GRID_HEIGHT).map(move |y| IVec2::new(x, y)))
            .find(|position| !occupied.contains(position))
            .unwrap_or(IVec2::new(0, 0))
    }

    fn apply_length_delta(&mut self, delta: i32) {
        if delta > 0 {
            if let Some(tail) = self.body.last().copied() {
                for _ in 0..delta {
                    self.body.push(tail);
                }
            }
        } else if delta < 0 {
            let removals = (-delta)
                .min((self.body.len().saturating_sub(MIN_SNAKE_LENGTH)) as i32);
            for _ in 0..removals {
                self.body.pop();
            }
        }
    }
}

fn initial_snake_body() -> Vec<IVec2> {
    vec![
        IVec2::new(GRID_WIDTH / 2, GRID_HEIGHT / 2),
        IVec2::new(GRID_WIDTH / 2 - 1, GRID_HEIGHT / 2),
        IVec2::new(GRID_WIDTH / 2 - 2, GRID_HEIGHT / 2),
    ]
}

fn level_obstacles(level: u32) -> Vec<IVec2> {
    match level {
        1 => Vec::new(),
        2 => (5..=14)
            .flat_map(|y| [IVec2::new(9, y), IVec2::new(20, y)])
            .collect(),
        3 => (6..=10)
            .flat_map(|x| [IVec2::new(x, 5), IVec2::new(x, 14)])
            .chain((19..=23).flat_map(|x| [IVec2::new(x, 5), IVec2::new(x, 14)]))
            .collect(),
        4 => vec![
            IVec2::new(6, 5),
            IVec2::new(7, 5),
            IVec2::new(6, 6),
            IVec2::new(7, 6),
            IVec2::new(22, 5),
            IVec2::new(23, 5),
            IVec2::new(22, 6),
            IVec2::new(23, 6),
            IVec2::new(6, 14),
            IVec2::new(7, 14),
            IVec2::new(6, 15),
            IVec2::new(7, 15),
            IVec2::new(22, 14),
            IVec2::new(23, 14),
            IVec2::new(22, 15),
            IVec2::new(23, 15),
            IVec2::new(14, 9),
            IVec2::new(15, 9),
            IVec2::new(14, 10),
            IVec2::new(15, 10),
        ],
        _ => (6..=13)
            .flat_map(|y| [IVec2::new(8, y), IVec2::new(21, y)])
            .chain((12..=17).flat_map(|x| [IVec2::new(x, 4), IVec2::new(x, 15)]))
            .chain([IVec2::new(14, 7), IVec2::new(15, 7), IVec2::new(14, 12), IVec2::new(15, 12)])
            .collect(),
    }
}

fn main() {
    let profile = Profile::load();
    let difficulty = profile.selected_difficulty;
    let level = profile.current_level.clamp(1, MAX_LEVEL);

    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Rust 贪吃蛇".into(),
                resolution: (1240.0_f32, 840.0_f32).into(),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(profile)
        .insert_resource(Game::new(difficulty, level))
        .insert_resource(MenuSelection::default())
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                handle_menu_input,
                handle_game_input,
                handle_direction_input,
                move_snake,
                check_food,
                sync_snake,
                animate_food,
                update_ui,
                update_window_title,
            )
                .chain(),
        )
        .run();
}

fn setup(
    mut commands: Commands,
    mut game: ResMut<Game>,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    commands.spawn(Camera2d);
    spawn_board(&mut commands);

    let mut body_materials = Vec::with_capacity(13);
    for index in 0..13 {
        let fade = index as f32 / 12.0;
        body_materials.push(materials.add(Color::srgb(
            0.12,
            0.78 - 0.28 * fade,
            0.48 - 0.13 * fade,
        )));
    }

    let snake_visuals = SnakeVisuals {
        head_mesh: meshes.add(Capsule2d::new(15.0, CELL_SIZE - 12.0)),
        body_mesh: meshes.add(Capsule2d::new(11.0, CELL_SIZE - 10.0)),
        tail_mesh: meshes.add(Triangle2d::new(
            Vec2::new(-10.0, 12.0),
            Vec2::new(10.0, 12.0),
            Vec2::new(0.0, -12.0),
        )),
        head_material: materials.add(Color::srgb(0.22, 1.0, 0.62)),
        body_materials,
    };
    commands.insert_resource(snake_visuals.clone());

    spawn_snake(&mut commands, &game, &snake_visuals);
    spawn_obstacles(&mut commands, &game);

    let mut occupied = game.body.iter().copied().collect::<HashSet<_>>();
    occupied.extend(level_obstacles(game.level));
    spawn_food(&mut commands, &mut game, &occupied);
    spawn_ui(&mut commands, &asset_server);
}

fn handle_menu_input(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut game: ResMut<Game>,
    mut profile: ResMut<Profile>,
    segments: Query<Entity, With<SnakeSegment>>,
    foods: Query<Entity, With<FoodItem>>,
    obstacles: Query<Entity, With<Obstacle>>,
    snake_visuals: Res<SnakeVisuals>,
    mut menu_selection: ResMut<MenuSelection>,
    mut exit: EventWriter<AppExit>,
) {
    if game.state == GameState::Playing {
        return;
    }

    let actions = menu_actions(game.state);
    let action_count = actions.len();
    if action_count == 0 {
        return;
    }

    if keys.just_pressed(KeyCode::ArrowUp) {
        menu_selection.index = menu_selection.index.saturating_sub(1);
    } else if keys.just_pressed(KeyCode::ArrowDown) {
        menu_selection.index = (menu_selection.index + 1).min(action_count - 1);
    }

    let selected_action = actions[menu_selection.index.min(action_count - 1)];

    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space) {
        match selected_action {
            MenuAction::Continue | MenuAction::Resume => {
                start_level(
                    &mut commands,
                    &mut game,
                    &snake_visuals,
                    &segments,
                    &foods,
                    &obstacles,
                );
                game.state = GameState::Playing;
            }
            MenuAction::NewGame => {
                game.level = 1;
                game.total_score = 0;
                profile.current_level = 1;
                profile.save();
                start_level(
                    &mut commands,
                    &mut game,
                    &snake_visuals,
                    &segments,
                    &foods,
                    &obstacles,
                );
                game.state = GameState::Playing;
            }
            MenuAction::Difficulty => {
                game.difficulty = match game.difficulty {
                    Difficulty::Easy => Difficulty::Normal,
                    Difficulty::Normal => Difficulty::Hard,
                    Difficulty::Hard => Difficulty::Easy,
                };
                profile.selected_difficulty = game.difficulty;
                profile.save();
            }
            MenuAction::Level => {
                game.level = (game.level % profile.unlocked_level) + 1;
                profile.current_level = game.level;
                profile.save();
                start_level(
                    &mut commands,
                    &mut game,
                    &snake_visuals,
                    &segments,
                    &foods,
                    &obstacles,
                );
            }
            MenuAction::Exit => {
                exit.send(AppExit::Success);
            }
            MenuAction::Restart | MenuAction::Retry | MenuAction::Replay => {
                game.total_score = 0;
                start_level(
                    &mut commands,
                    &mut game,
                    &snake_visuals,
                    &segments,
                    &foods,
                    &obstacles,
                );
                game.state = GameState::Playing;
            }
            MenuAction::Next => {
                game.level = (game.level + 1).min(MAX_LEVEL);
                profile.current_level = game.level;
                profile.unlocked_level = profile.unlocked_level.max(game.level);
                profile.save();
                start_level(
                    &mut commands,
                    &mut game,
                    &snake_visuals,
                    &segments,
                    &foods,
                    &obstacles,
                );
                game.state = GameState::Playing;
            }
            MenuAction::MainMenu => {
                game.state = GameState::Menu;
                profile.current_level = game.level;
                profile.save();
            }
        }
    } else if keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::ArrowRight) {
        let forward = keys.just_pressed(KeyCode::ArrowRight);
        match selected_action {
            MenuAction::Difficulty => {
                game.difficulty = if forward {
                    match game.difficulty {
                        Difficulty::Easy => Difficulty::Normal,
                        Difficulty::Normal => Difficulty::Hard,
                        Difficulty::Hard => Difficulty::Easy,
                    }
                } else {
                    match game.difficulty {
                        Difficulty::Easy => Difficulty::Hard,
                        Difficulty::Normal => Difficulty::Easy,
                        Difficulty::Hard => Difficulty::Normal,
                    }
                };
                profile.selected_difficulty = game.difficulty;
                profile.save();
            }
            MenuAction::Level => {
                if forward && game.level < profile.unlocked_level {
                    game.level += 1;
                } else if !forward && game.level > 1 {
                    game.level -= 1;
                }
                profile.current_level = game.level;
                profile.save();
                start_level(
                    &mut commands,
                    &mut game,
                    &snake_visuals,
                    &segments,
                    &foods,
                    &obstacles,
                );
            }
            _ => {}
        }
    } else if keys.just_pressed(KeyCode::KeyQ) || keys.just_pressed(KeyCode::Escape) {
        exit.send(AppExit::Success);
    }
}

fn handle_game_input(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut game: ResMut<Game>,
    mut profile: ResMut<Profile>,
    segments: Query<Entity, With<SnakeSegment>>,
    foods: Query<Entity, With<FoodItem>>,
    obstacles: Query<Entity, With<Obstacle>>,
    snake_visuals: Res<SnakeVisuals>,
    mut exit: EventWriter<AppExit>,
) {
    if game.state == GameState::Playing && keys.just_pressed(KeyCode::KeyP) {
        game.state = GameState::Paused;
    } else if game.state == GameState::Paused && keys.just_pressed(KeyCode::KeyP) {
        game.state = GameState::Playing;
    } else if keys.just_pressed(KeyCode::KeyM)
        && matches!(
            game.state,
            GameState::Playing | GameState::Paused | GameState::GameOver | GameState::Victory
        )
    {
        game.state = GameState::Menu;
        profile.current_level = game.level;
        profile.save();
    } else if keys.just_pressed(KeyCode::Escape) {
        game.state = GameState::Menu;
        profile.current_level = game.level;
        profile.save();
    } else if game.state == GameState::LevelComplete && keys.just_pressed(KeyCode::KeyN) {
        game.level = (game.level + 1).min(MAX_LEVEL);
        profile.current_level = game.level;
        profile.unlocked_level = profile.unlocked_level.max(game.level);
        profile.save();
        game.total_score += 0;
        start_level(
            &mut commands,
            &mut game,
            &snake_visuals,
            &segments,
            &foods,
            &obstacles,
        );
        game.state = GameState::Playing;
    } else if matches!(game.state, GameState::GameOver | GameState::Victory)
        && keys.just_pressed(KeyCode::KeyR)
    {
        game.total_score = 0;
        start_level(
            &mut commands,
            &mut game,
            &snake_visuals,
            &segments,
            &foods,
            &obstacles,
        );
        game.state = GameState::Playing;
    } else if matches!(
        game.state,
        GameState::LevelComplete | GameState::GameOver | GameState::Victory
    ) && keys.just_pressed(KeyCode::KeyR)
    {
        game.total_score = 0;
        start_level(
            &mut commands,
            &mut game,
            &snake_visuals,
            &segments,
            &foods,
            &obstacles,
        );
        game.state = GameState::Playing;
    } else if game.state == GameState::Paused && keys.just_pressed(KeyCode::KeyR) {
        game.total_score = 0;
        start_level(
            &mut commands,
            &mut game,
            &snake_visuals,
            &segments,
            &foods,
            &obstacles,
        );
        game.state = GameState::Playing;
    } else if matches!(
        game.state,
        GameState::GameOver | GameState::Victory
    ) && keys.just_pressed(KeyCode::KeyN)
    {
        game.level = 1;
        game.total_score = 0;
        profile.current_level = 1;
        profile.save();
        start_level(
            &mut commands,
            &mut game,
            &snake_visuals,
            &segments,
            &foods,
            &obstacles,
        );
        game.state = GameState::Playing;
    } else if keys.just_pressed(KeyCode::KeyQ) {
        exit.send(AppExit::Success);
    }
}

fn handle_direction_input(keys: Res<ButtonInput<KeyCode>>, mut game: ResMut<Game>) {
    if game.state != GameState::Playing {
        return;
    }

    let direction = game.direction;
    if (keys.just_pressed(KeyCode::ArrowUp) || keys.just_pressed(KeyCode::KeyW))
        && direction.y != -1
    {
        game.pending_direction = IVec2::new(0, 1);
    } else if (keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::KeyS))
        && direction.y != 1
    {
        game.pending_direction = IVec2::new(0, -1);
    } else if (keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::KeyA))
        && direction.x != 1
    {
        game.pending_direction = IVec2::new(-1, 0);
    } else if (keys.just_pressed(KeyCode::ArrowRight) || keys.just_pressed(KeyCode::KeyD))
        && direction.x != -1
    {
        game.pending_direction = IVec2::new(1, 0);
    }
}

fn move_snake(
    time: Res<Time>,
    mut game: ResMut<Game>,
    mut profile: ResMut<Profile>,
    obstacles: Query<&GridPosition, With<Obstacle>>,
) {
    if game.state != GameState::Playing {
        return;
    }

    game.move_timer += time.delta_secs();
    if game.move_timer < game.move_interval() {
        return;
    }

    game.move_timer = 0.0;
    game.direction = game.pending_direction;
    let new_head = game.body[0] + game.direction;
    let hit_wall = new_head.x < 0
        || new_head.x >= GRID_WIDTH
        || new_head.y < 0
        || new_head.y >= GRID_HEIGHT;
    let hit_obstacle = obstacles.iter().any(|position| position.0 == new_head);
    let hit_self = game.body[1..].contains(&new_head);

    if hit_wall || hit_obstacle || hit_self {
        game.state = GameState::GameOver;
        profile.games_played += 1;
        profile.record_best_score(game.difficulty, game.total_score);
        profile.save();
        return;
    }

    game.body.insert(0, new_head);
    game.body.pop();
    game.needs_sync = true;
}

fn check_food(
    mut commands: Commands,
    mut game: ResMut<Game>,
    mut profile: ResMut<Profile>,
    foods: Query<(Entity, &GridPosition, &FoodItem)>,
    obstacles: Query<&GridPosition, With<Obstacle>>,
) {
    if game.state != GameState::Playing {
        return;
    }

    let head = game.body[0];

    for (entity, position, food) in &foods {
        if position.0 != head {
            continue;
        }

        commands.entity(entity).despawn();
        let gained = food.kind.points() * game.difficulty.score_multiplier();
        game.level_score += gained;
        game.total_score += gained;
        game.apply_length_delta(food.kind.length_delta());
        game.needs_sync = true;
        profile.total_food += 1;
        profile.record_best_score(game.difficulty, game.total_score);
        profile.save();

        let mut occupied = game.body.iter().copied().collect::<HashSet<_>>();
        occupied.extend(obstacles.iter().map(|position| position.0));
        spawn_food(&mut commands, &mut game, &occupied);

        if game.level_score >= game.level_target() {
            if game.level == MAX_LEVEL {
                game.state = GameState::Victory;
            } else {
                game.state = GameState::LevelComplete;
                let next_level = (game.level + 1).min(MAX_LEVEL);
                profile.unlocked_level = profile.unlocked_level.max(next_level);
            }
            profile.save();
        }
    }
}

fn sync_snake(
    mut commands: Commands,
    mut game: ResMut<Game>,
    segments: Query<Entity, With<SnakeSegment>>,
    snake_visuals: Res<SnakeVisuals>,
) {
    if !game.needs_sync {
        return;
    }

    game.needs_sync = false;
    for entity in &segments {
        commands.entity(entity).despawn();
    }
    spawn_snake(&mut commands, &game, &snake_visuals);
}

fn spawn_snake(commands: &mut Commands, game: &Game, visuals: &SnakeVisuals) {
    for (index, position) in game.body.iter().enumerate() {
        let is_head = index == 0;
        let is_tail = index == game.body.len().saturating_sub(1) && game.body.len() > 1;
        let fade = index.min(12) as f32 / 12.0;
        let direction = if is_head {
            game.direction
        } else {
            game.body[index - 1] - *position
        };
        let angle = (direction.x as f32).atan2(direction.y as f32);
        let radius_scale = if is_head {
            1.18
        } else if is_tail {
            0.88
        } else {
            1.0 - 0.22 * fade
        };

        let mut transform = grid_transform(
            *position,
            if is_head { 2.0 } else { 1.0 },
        );
        transform.rotation = Quat::from_rotation_z(angle);
        transform.scale = Vec3::new(radius_scale, 1.0, 1.0);

        let mesh = if is_head {
            visuals.head_mesh.clone()
        } else if is_tail {
            visuals.tail_mesh.clone()
        } else {
            visuals.body_mesh.clone()
        };

        let material = if is_head {
            visuals.head_material.clone()
        } else {
            visuals.body_materials[index.min(12)].clone()
        };

        commands.spawn((
            Mesh2d(mesh),
            MeshMaterial2d(material),
            transform,
            GridPosition(*position),
            SnakeSegment,
        ));
    }
}

fn spawn_board(commands: &mut Commands) {
    commands.spawn((
        Sprite {
            color: Color::srgb(0.045, 0.08, 0.075),
            custom_size: Some(Vec2::new(
                GRID_WIDTH as f32 * CELL_SIZE + 24.0,
                GRID_HEIGHT as f32 * CELL_SIZE + 24.0,
            )),
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, -2.0),
    ));

    for x in 0..GRID_WIDTH {
        for y in 0..GRID_HEIGHT {
            commands.spawn((
                Sprite {
                    color: Color::srgba(0.16, 0.42, 0.32, 0.28),
                    custom_size: Some(Vec2::new(3.0, 3.0)),
                    ..default()
                },
                grid_transform(IVec2::new(x, y), -1.0),
            ));
        }
    }

    let board_width = GRID_WIDTH as f32 * CELL_SIZE + 32.0;
    let board_height = GRID_HEIGHT as f32 * CELL_SIZE + 32.0;
    let border_color = Color::srgb(0.2, 0.85, 0.55);
    let horizontal = Vec2::new(board_width, 8.0);
    let vertical = Vec2::new(8.0, board_height);

    for (size, position) in [
        (horizontal, Vec3::new(0.0, board_height / 2.0, -1.5)),
        (horizontal, Vec3::new(0.0, -board_height / 2.0, -1.5)),
        (vertical, Vec3::new(-board_width / 2.0, 0.0, -1.5)),
        (vertical, Vec3::new(board_width / 2.0, 0.0, -1.5)),
    ] {
        commands.spawn((
            Sprite {
                color: border_color,
                custom_size: Some(size),
                ..default()
            },
            Transform::from_translation(position),
        ));
    }
}

fn spawn_obstacles(commands: &mut Commands, game: &Game) {
    for position in level_obstacles(game.level) {
        commands.spawn((
            Sprite {
                color: Color::srgb(0.18, 0.22, 0.29),
                custom_size: Some(Vec2::new(37.0, 37.0)),
                ..default()
            },
            grid_transform(position, 0.5),
            GridPosition(position),
            Obstacle,
        ));
    }
}

fn spawn_food(commands: &mut Commands, game: &mut Game, occupied: &HashSet<IVec2>) {
    let kind = game.next_food_kind();
    let position = game.random_free_position(occupied);

    commands.spawn((
        Sprite {
            color: kind.color(),
                custom_size: Some(Vec2::new(30.0, 30.0)),
            ..default()
        },
        grid_transform(position, 3.0),
        GridPosition(position),
        FoodItem { kind },
    ));
}

fn animate_food(time: Res<Time>, mut foods: Query<&mut Transform, With<FoodItem>>) {
    let pulse = 0.9 + 0.08 * (time.elapsed_secs() * 5.0).sin();
    for mut transform in &mut foods {
        transform.scale = Vec3::splat(pulse);
    }
}

fn spawn_ui(commands: &mut Commands, asset_server: &AssetServer) {
    let chinese_font = if let Some(path) = chinese_font_path() {
        asset_server.load(path.as_path())
    } else {
        default()
    };

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(20.0),
                left: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Px(78.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|parent| {
            parent
                .spawn((
                    Node {
                        width: Val::Px(560.0),
                        height: Val::Px(64.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        padding: UiRect::all(Val::Px(10.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.02, 0.06, 0.05, 0.62)),
                    BorderColor(Color::srgba(0.22, 0.88, 0.58, 0.75)),
                    BorderRadius::all(Val::Px(18.0)),
                ))
                .with_child((
                    Text::default(),
                    TextLayout::new_with_justify(JustifyText::Center),
                    TextFont {
                        font: chinese_font.clone(),
                        font_size: 20.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.94, 1.0, 0.96)),
                    Node {
                        width: Val::Percent(100.0),
                        ..default()
                    },
                    HudText,
                ));
        });

    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.68)),
            Visibility::Visible,
            MenuRoot,
        ))
        .with_children(|parent| {
            parent
                .spawn((
                    Node {
                        width: Val::Px(880.0),
                        height: Val::Px(700.0),
                        padding: UiRect::all(Val::Px(8.0)),
                        border: UiRect::all(Val::Px(1.5)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.02, 0.09, 0.08, 0.82)),
                    BorderColor(Color::srgba(0.25, 0.95, 0.75, 0.85)),
                    BorderRadius::all(Val::Px(30.0)),
                ))
                .with_children(|parent| {
                    parent
                        .spawn((
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Px(640.0),
                                padding: UiRect::all(Val::Px(30.0)),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::FlexStart,
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.01, 0.06, 0.05, 0.94)),
                            BorderRadius::all(Val::Px(25.0)),
                        ))
                        .with_children(|parent| {
                            parent
                                .spawn((
                                    Node {
                                        width: Val::Percent(100.0),
                                        height: Val::Px(140.0),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        flex_direction: FlexDirection::Column,
                                        ..default()
                                    },
                                ))
                                .with_children(|parent| {
                                    parent.spawn((
                                        Text::new("Rust 贪吃蛇"),
                                        TextLayout::new_with_justify(JustifyText::Center),
                                        TextFont {
                                            font: chinese_font.clone(),
                                            font_size: 46.0,
                                            ..default()
                                        },
                                        TextColor(Color::srgb(0.95, 1.0, 0.95)),
                                        Node {
                                            margin: UiRect::bottom(Val::Px(12.0)),
                                            ..default()
                                        },
                                    ));

                                    parent.spawn((
                                        Text::default(),
                                        TextLayout::new_with_justify(JustifyText::Center),
                                        TextFont {
                                            font: chinese_font.clone(),
                                            font_size: 20.0,
                                            ..default()
                                        },
                                        TextColor(Color::srgb(0.82, 0.94, 0.88)),
                                        Node {
                                            margin: UiRect::bottom(Val::Px(0.0)),
                                            ..default()
                                        },
                                        MenuSubtitleText,
                                    ));
                                });

                            parent
                                .spawn((
                                    Node {
                                        width: Val::Percent(100.0),
                                        flex_direction: FlexDirection::Column,
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::Center,
                                        ..default()
                                    },
                                ))
                                .with_children(|parent| {
                                    for index in 0..5 {
                                        parent
                                            .spawn((
                                                Button,
                                                Node {
                                                    width: Val::Px(640.0),
                                                    height: Val::Px(56.0),
                                                    justify_content: JustifyContent::Center,
                                                    align_items: AlignItems::Center,
                                                    margin: UiRect::top(Val::Px(12.0)),
                                                    padding: UiRect::all(Val::Px(10.0)),
                                                    border: UiRect::all(Val::Px(1.0)),
                                                    ..default()
                                                },
                                                BackgroundColor(Color::srgba(0.02, 0.08, 0.07, 0.82)),
                                                BorderColor(Color::srgba(0.25, 0.95, 0.75, 0.55)),
                                                BorderRadius::all(Val::Px(17.0)),
                                                MenuButtonNode { index },
                                            ))
                                            .with_child((
                                                Text::default(),
                                                TextLayout::new_with_justify(JustifyText::Center),
                                                TextFont {
                                                    font: chinese_font.clone(),
                                                    font_size: 22.0,
                                                    ..default()
                                                },
                                                TextColor(Color::srgb(0.9, 1.0, 0.95)),
                                                MenuButtonText { index },
                                            ));
                                    }
                                });
                        });
                });
        });
}

fn chinese_font_path() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        return Some(PathBuf::from(
            "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
        ));
    }

    if cfg!(target_os = "windows") {
        return [
            r"C:\Windows\Fonts\simhei.ttf",
            r"C:\Windows\Fonts\Deng.ttf",
            r"C:\Windows\Fonts\simkai.ttf",
        ]
        .iter()
        .map(PathBuf::from)
        .find(|path| path.exists());
    }

    None
}

fn update_ui(
    game: Res<Game>,
    profile: Res<Profile>,
    mut hud: Query<
        &mut Text,
        (
            With<HudText>,
            Without<MenuSubtitleText>,
            Without<MenuButtonText>,
        ),
    >,
    mut menu_root: Query<
        &mut Visibility,
        (With<MenuRoot>, Without<MenuButtonNode>, Without<MenuButtonText>),
    >,
    mut subtitle: Query<
        &mut Text,
        (
            With<MenuSubtitleText>,
            Without<HudText>,
            Without<MenuButtonText>,
        ),
    >,
    mut button_nodes: Query<
        (
            &MenuButtonNode,
            &mut BackgroundColor,
            &mut BorderColor,
            &mut Visibility,
        ),
        (
            With<MenuButtonNode>,
            Without<MenuRoot>,
            Without<HudText>,
            Without<MenuSubtitleText>,
            Without<MenuButtonText>,
        ),
    >,
    mut button_texts: Query<
        (&MenuButtonText, &mut Text, &mut TextColor),
        (
            With<MenuButtonText>,
            Without<HudText>,
            Without<MenuSubtitleText>,
            Without<MenuRoot>,
        ),
    >,
    mut menu_selection: ResMut<MenuSelection>,
) {
    if let Some(mut hud) = hud.iter_mut().next() {
        hud.0 = format!(
            "第 {}/{} 关  |  {}  |  得分 {}  |  进度 {}/{}  |  长度 {}  |  最高分 {}\n绿 +1  |  金 +2  |  紫 -1",
            game.level,
            MAX_LEVEL,
            game.difficulty.label(),
            game.total_score,
            game.level_score,
            game.level_target(),
            game.body.len(),
            profile.best_score(game.difficulty),
        );
    }

    let show_menu = game.state != GameState::Playing;
    if let Some(mut visibility) = menu_root.iter_mut().next() {
        *visibility = if show_menu {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }

    if game.state != menu_selection.last_state {
        menu_selection.index = 0;
        menu_selection.last_state = game.state;
    }

    if let Some(mut subtitle) = subtitle.iter_mut().next() {
        subtitle.0 = match game.state {
            GameState::Menu => format!(
                "存档：第 {}/{} 关  |  {}  |  最高分 {}",
                profile.current_level,
                MAX_LEVEL,
                profile.selected_difficulty.label(),
                profile.best_score(profile.selected_difficulty),
            ),
            GameState::Paused => format!(
                "得分：{}  |  第 {}/{} 关",
                game.total_score, game.level, MAX_LEVEL,
            ),
            GameState::LevelComplete => format!(
                "第 {} 关完成  |  得分：{}",
                game.level, game.total_score,
            ),
            GameState::GameOver => format!(
                "得分：{}  |  最高分：{}",
                game.total_score,
                profile.best_score(game.difficulty),
            ),
            GameState::Victory => format!(
                "全部通关  |  得分：{}  |  最高分：{}",
                game.total_score,
                profile.best_score(game.difficulty),
            ),
            GameState::Playing => String::new(),
        };
    }

    let actions = menu_actions(game.state);
    for (button, mut background, mut border, mut visibility) in button_nodes.iter_mut() {
        if actions.get(button.index).is_none() {
            *visibility = Visibility::Hidden;
            continue;
        };

        *visibility = Visibility::Visible;

        if button.index == menu_selection.index {
            *background = BackgroundColor(Color::srgba(0.03, 0.15, 0.12, 0.96));
            *border = BorderColor(Color::srgb(0.25, 0.95, 0.75));
        } else {
            *background = BackgroundColor(Color::srgba(0.02, 0.08, 0.07, 0.82));
            *border = BorderColor(Color::srgba(0.25, 0.95, 0.75, 0.55));
        }
    }

    for (button, mut text, mut text_color) in button_texts.iter_mut() {
        let Some(action) = actions.get(button.index).copied() else {
            continue;
        };

        text.0 = menu_action_label(action, &game, &profile);
        if button.index == menu_selection.index {
            *text_color = TextColor(Color::srgb(1.0, 1.0, 0.98));
        } else {
            *text_color = TextColor(Color::srgb(0.88, 0.98, 0.93));
        }
    }
}

fn start_level(
    commands: &mut Commands,
    game: &mut Game,
    visuals: &SnakeVisuals,
    segments: &Query<Entity, With<SnakeSegment>>,
    foods: &Query<Entity, With<FoodItem>>,
    obstacles: &Query<Entity, With<Obstacle>>,
) {
    for entity in segments {
        commands.entity(entity).despawn();
    }
    for entity in foods {
        commands.entity(entity).despawn();
    }
    for entity in obstacles {
        commands.entity(entity).despawn();
    }

    game.reset_level();
    spawn_snake(commands, game, visuals);
    spawn_obstacles(commands, game);

    let mut occupied = game.body.iter().copied().collect::<HashSet<_>>();
    occupied.extend(level_obstacles(game.level));
    spawn_food(commands, game, &occupied);
}

fn grid_to_world(position: IVec2) -> Vec3 {
    Vec3::new(
        (position.x as f32 - (GRID_WIDTH - 1) as f32 / 2.0) * CELL_SIZE,
        (position.y as f32 - (GRID_HEIGHT - 1) as f32 / 2.0) * CELL_SIZE,
        0.0,
    )
}

fn grid_transform(position: IVec2, z: f32) -> Transform {
    let mut transform = Transform::from_translation(grid_to_world(position));
    transform.translation.z = z;
    transform
}

fn update_window_title(game: Res<Game>, profile: Res<Profile>, mut windows: Query<&mut Window>) {
    let Some(mut window) = windows.iter_mut().next() else {
        return;
    };

    let state_text = match game.state {
        GameState::Menu => format!(
            "菜单：1/2/3 难度，左右选择关卡（已解锁 {}），回车/空格开始 - 最高分 {}",
            profile.unlocked_level,
            profile.best_score(game.difficulty),
        ),
        GameState::Playing => format!(
            "第 {}/{} 关 - {} - 得分 {} - 进度 {}/{} - 长度 {}",
            game.level,
            MAX_LEVEL,
            game.difficulty.label(),
            game.total_score,
            game.level_score,
            game.level_target(),
            game.body.len(),
        ),
        GameState::Paused => "已暂停 - P 继续，M 主菜单".into(),
        GameState::LevelComplete => format!(
            "第 {} 关完成 - 得分 {} - N 下一关，M 主菜单",
            game.level, game.total_score,
        ),
        GameState::GameOver => format!(
            "游戏结束 - 得分 {} - 最高分 {} - R 重试，M 主菜单",
            game.total_score,
            profile.best_score(game.difficulty),
        ),
        GameState::Victory => format!(
            "全部通关 - 得分 {} - 最高分 {} - R 重玩，M 主菜单",
            game.total_score,
            profile.best_score(game.difficulty),
        ),
    };
    window.title = format!("Rust 贪吃蛇 | {state_text}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snake_length_grows_and_shrinks() {
        let mut game = Game::new(Difficulty::Normal, 1);
        game.apply_length_delta(2);
        assert_eq!(game.body.len(), 5);

        game.apply_length_delta(-1);
        assert_eq!(game.body.len(), 4);

        game.apply_length_delta(-10);
        assert_eq!(game.body.len(), MIN_SNAKE_LENGTH);
    }

    #[test]
    fn food_cycle_contains_grow_bonus_and_shrink() {
        let mut game = Game::new(Difficulty::Easy, 1);
        let kinds = (0..7)
            .map(|_| game.next_food_kind())
            .collect::<Vec<_>>();
        assert!(kinds.contains(&FoodKind::Grow));
        assert!(kinds.contains(&FoodKind::Bonus));
        assert!(kinds.contains(&FoodKind::Shrink));
    }

    #[test]
    fn grid_y_axis_points_up_on_screen() {
        assert!(grid_to_world(IVec2::new(0, 1)).y > grid_to_world(IVec2::new(0, 0)).y);
    }
}
