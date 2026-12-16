use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, MouseEvent};

use crate::behavior::drag::DragBehavior;
use crate::behavior::model::BehaviorType;
use crate::builder::Builder;
use crate::callback::ErasedFnPointer;
use crate::data::{CANVAS_HEIGHT, CANVAS_WIDTH};
use crate::loc::Loc;
use crate::log;
use crate::model::{
    Callback, Event, Interface, LevelData, LocInfo, Plant, Scene, SpriteType, State,
};
use crate::scene::home::HomeScene;
use crate::scene::level::LevelScene;
use crate::scene::level_select::{LevelSelectAction, LevelSelectScene};
use crate::sprites::guideline::Guideline;
use crate::sprites::model::{Offset, Pos, Update};
use crate::sprites::plants::plant::PlantSprite;
use crate::sprites::sprite_wrap::SpriteWrap;
use crate::util::{get_random_int, window};
use crate::{fps::Fps, time_system::TimeSystem};

const SUN_VALUE: u32 = 25;
const BULLET_DAMAGE: f64 = 20.0;
const MAX_SELECTED_SEEDS: usize = 10;

pub struct Game {
    pub time_system: TimeSystem,
    pub fps: Fps,
    pub time_rate: f64,

    pub builder: Builder,

    pub canvas: HtmlCanvasElement,
    pub context: CanvasRenderingContext2d,

    pub enter: Rc<Cell<bool>>,
    pub pressed: Rc<Cell<bool>>,
    pub dragging: Rc<Cell<bool>>,
    pub cur_pos: Rc<Cell<Pos>>,

    pub sprites: Vec<SpriteWrap>,
    pub pending_callbacks: Vec<Callback>,

    pub now: f64,
    pub last_update_time: f64,

    pub level_data: Vec<LevelData>,
    pub level_results: Vec<bool>,

    pub cur_level: LevelData,
    pub cur_level_index: usize,

    pub selected_seeds: Vec<String>,
    pub pending_seed: Option<String>,
    pub card_ready: HashMap<String, f64>,

    pub last_gc_time: f64,
    pub last_sun_produce: f64,
    pub sun_produce_rate: f64,
    pub battle_start_time: f64,
    pub wave_index: usize,
    pub next_wave_time: f64,
    pub wave_banner_until: f64,
    pub next_bowl_time: f64,
    pub next_conveyor_time: f64,
    pub bowl_ready: usize,
    pub bowl_selected: bool,
    pub bowling_nuts: Vec<BowlingNut>,

    pub state: State,

    pub sun: u32,
}

impl Game {
    pub fn new() -> Game {
        let document = window().document().unwrap();
        let canvas = Game::create_canvas(CANVAS_WIDTH, CANVAS_HEIGHT);
        let context = Game::get_canvas_context(&canvas);

        document.body().unwrap().append_child(&canvas).unwrap();

        Game {
            now: 0.0,
            last_update_time: 0.0,
            time_system: TimeSystem::new(),
            fps: Fps::new(),
            time_rate: 1.0,

            builder: Builder::new(),

            canvas,
            context,

            enter: Rc::new(Cell::new(false)),
            cur_pos: Rc::new(Cell::new(Pos::new(0.0, 0.0))),
            pressed: Rc::new(Cell::new(false)),
            dragging: Rc::new(Cell::new(false)),

            sprites: vec![],
            pending_callbacks: vec![],

            level_data: vec![],
            level_results: vec![],

            cur_level: LevelData::new_default(),
            cur_level_index: 0,

            selected_seeds: vec![],
            pending_seed: None,
            card_ready: HashMap::new(),

            last_gc_time: 0.0,
            last_sun_produce: 0.0,
            sun_produce_rate: 10000.0,
            battle_start_time: 0.0,
            wave_index: 0,
            next_wave_time: f64::INFINITY,
            wave_banner_until: 0.0,
            next_bowl_time: 0.0,
            next_conveyor_time: 0.0,
            bowl_ready: 0,
            bowl_selected: false,
            bowling_nuts: vec![],

            state: State::new(),

            sun: 150,
        }
    }

    pub fn create_canvas(width: u32, height: u32) -> HtmlCanvasElement {
        let document = window().document().unwrap();
        let canvas = document
            .create_element("canvas")
            .unwrap()
            .dyn_into::<HtmlCanvasElement>()
            .unwrap();

        canvas.set_width(width);
        canvas.set_height(height);

        return canvas;
    }

    pub fn get_canvas_context(canvas: &HtmlCanvasElement) -> CanvasRenderingContext2d {
        return canvas
            .get_context("2d")
            .unwrap()
            .unwrap()
            .dyn_into::<CanvasRenderingContext2d>()
            .unwrap();
    }

    pub fn init(&mut self) {
        self.time_system.start();
        self.now = 0.0;
        self.last_update_time = 0.0;
        self.create_home_scene();
    }

    /* 场景切换 */
    fn create_home_scene(&mut self) {
        self.sprites.clear();
        self.pending_callbacks.clear();
        self.selected_seeds.clear();
        self.pending_seed = None;
        self.state.scene = Scene::Home;
        self.state.selected_card = false;

        let mut homes = HomeScene::create(&self.builder);

        self.register_callback(
            &mut homes,
            SpriteType::Interface(Interface::SelectorAdventureButton),
            BehaviorType::Click,
            Callback::ShowReady,
        );

        self.register_callback(
            &mut homes,
            SpriteType::Interface(Interface::SelectorZombieHand),
            BehaviorType::Frequency,
            Callback::TurnToLevelSelectScene,
        );

        self.sprites.extend(homes);
    }

    fn goto_level_select(&mut self) {
        self.sprites.clear();
        self.pending_callbacks.clear();
        self.selected_seeds.clear();
        self.pending_seed = None;
        self.state.scene = Scene::LevelSelect;
        self.state.selected_card = false;
        self.cur_pos.set(Pos::new(0.0, 0.0));

        self.sprites.extend(LevelSelectScene::create(&self.builder));
    }

    fn start_level(&mut self, index: usize) {
        if index >= self.level_data.len() {
            return;
        }

        self.cur_level = self.level_data[index].clone();
        self.cur_level_index = index;
        self.sprites.clear();
        self.pending_callbacks.clear();
        self.selected_seeds.clear();
        self.pending_seed = None;
        self.state.scene = Scene::LevelPrepare;
        self.state.selected_card = false;
        self.state.cur_sun = 0;
        self.sun = self.cur_level.initial_sun;
        self.card_ready.clear();
        self.wave_index = 0;
        self.next_wave_time = f64::INFINITY;
        self.wave_banner_until = 0.0;
        self.bowling_nuts.clear();
        self.next_bowl_time = 0.0;
        self.next_conveyor_time = 0.0;
        self.bowl_ready = 0;
        self.bowl_selected = false;
        self.last_gc_time = self.now;
        self.last_sun_produce = self.now;
        self.battle_start_time = 0.0;

        self.create_level_background();
        self.toggle_behaviors(&vec![BehaviorType::Scroll], true);
    }

    /* 场景构建 */
    fn create_level_background(&mut self) {
        let mut level_scenes = LevelScene::create(&self.builder, &self.cur_level.scenes[0..1]);

        self.register_callback(
            &mut level_scenes,
            SpriteType::Interface(Interface::Background1),
            BehaviorType::Scroll,
            Callback::ChoosePlantCard,
        );

        self.sprites.extend(level_scenes);
    }

    fn create_level_scene(&mut self) {
        let mut level_scenes = LevelScene::create(&self.builder, &self.cur_level.scenes[1..]);

        self.register_callback(
            &mut level_scenes,
            SpriteType::Interface(Interface::PrepareGrowPlants),
            BehaviorType::Frequency,
            Callback::StartBattle,
        );

        self.sprites.extend(level_scenes);

        // 给每行割草机标记所属行
        let mut row = 0;

        for sprite in &mut self.sprites {
            if sprite.name() == SpriteType::Interface(Interface::LawnCleaner) {
                sprite.update_loc(row, 0);
                row += 1;
            }
        }
    }

    fn create_flag(&mut self) {
        let flags = LevelScene::flag(&self.builder, self.cur_level.flag_num);

        self.sprites.extend(flags);
    }

    fn create_guideline(&mut self) {
        self.sprites.push(Guideline::new());
    }

    fn create_plants(&mut self) {
        let plants = LevelScene::plants(&self.builder, &self.cur_level.plants);

        self.sprites.extend(plants);
    }

    fn create_zombies(&mut self) {
        let zombies = LevelScene::zombies(&self.builder, &self.cur_level.zombies);

        self.sprites.extend(zombies);
    }

    fn create_plant_card_left(&mut self) {
        let selected_seeds = self.selected_seeds.clone();

        for (index, card) in selected_seeds.iter().enumerate() {
            let pos = Pos::new(0.0, 60.0 * index as f64);

            if let Some(mut card) = self.build_plant_card(card, pos) {
                let pointer = self.map_callback(Callback::CardClick);

                card.register_callback(BehaviorType::Click, pointer);

                self.sprites.push(card);
            }
        }
    }

    fn build_plant_card(&self, card: &str, pos: Pos) -> Option<SpriteWrap> {
        let mut data = self.builder.get_data(&format!("card/{}", card));

        data.pos = vec![pos];
        data.scale = 1.0;

        let mut cards = self.builder.create_sprite("card", card, Some(data));

        cards.pop().map(|mut card| {
            card.update_loc(99, 99);
            // 卡片本身不允许被拖动，拖动的是待种植的植物
            card.behaviors
                .retain(|behavior| behavior.name() != BehaviorType::Drag);

            card
        })
    }

    /* 关卡流程 */
    fn show_ready(&mut self) {
        if self.state.scene != Scene::Home {
            return;
        }

        self.toggle_behaviors(&vec![BehaviorType::Frequency], true);
    }

    fn turn_to_level_select_scene(&mut self) {
        if self.state.scene == Scene::Home {
            self.goto_level_select();
        }
    }

    fn choose_plant_card(&mut self) {
        if self.state.scene != Scene::LevelPrepare {
            return;
        }

        if self.state.selected_card {
            self.create_flag();
            self.create_guideline();
            self.create_level_scene();
            self.schedule_draw_order();
            self.toggle_behaviors(&vec![BehaviorType::Frequency], true);
        } else if self.cur_level.fixed_cards || self.cur_level.bowling || self.cur_level.conveyor {
            // 1-1 ~ 1-7 固定植物；1-5 保龄球；1-10 传送带，都不进入选卡界面
            self.state.selected_card = true;

            if !self.cur_level.bowling && !self.cur_level.conveyor {
                self.selected_seeds = self.cur_level.plant_cards.clone();
                self.create_plant_card_left();
            }

            let mut sun_back =
                self.builder
                    .from_name_and_pos("interface", "SunBack", vec![Pos::new(100.0, 0.0)]);

            self.sprites.extend(sun_back.drain(..));
            self.create_flag();
            self.create_guideline();
            self.create_level_scene();
            self.schedule_draw_order();

            // 固定卡/保龄球/传送带流程没有“背景回滚”步骤，直接把背景复位
            if let Some(background) = self.find_sprite(SpriteType::Interface(Interface::Background1))
            {
                background.update_draw_info(
                    Some(Pos::new(0.0, 0.0)),
                    Some(Offset::new(115.0, 0.0)),
                );
            }

            self.toggle_behaviors(&vec![BehaviorType::Frequency], true);
        } else {
            self.prepare_choose_card();
        }
    }

    // 最右侧选择卡片
    fn prepare_choose_card(&mut self) {
        self.state.scene = Scene::ChoosingCard;

        let mut seed_chooser = LevelScene::seed_chooser(&self.builder);
        let mut plant_card = LevelScene::plant_seed(&self.builder, &self.cur_level.plant_cards);

        self.register_callbacks(
            &mut seed_chooser,
            SpriteType::Interface(Interface::SelectCardButton),
            BehaviorType::Click,
            &vec![Callback::ResetCardSelect, Callback::BattleSetup],
        );

        plant_card.iter_mut().for_each(|card| {
            card.register_callback(
                BehaviorType::Click,
                self.map_callback(Callback::SelectPlantSeed),
            )
        });

        self.sprites.extend(seed_chooser);
        self.sprites.extend(plant_card);
    }

    fn select_plant_seed(&mut self) {
        if self.state.scene != Scene::ChoosingCard || self.selected_seeds.len() >= MAX_SELECTED_SEEDS {
            return;
        }

        let card = match self.clicked_seed() {
            Some(card) => card,
            None => return,
        };

        if self.selected_seeds.contains(&card) {
            return;
        }

        self.selected_seeds.push(card.clone());
        self.mark_seed_selected(&card, true);
        self.add_plant_card(self.selected_seeds.len() - 1, &card);
    }

    fn add_plant_card(&mut self, index: usize, card: &str) {
        let pos = Pos::new(0.0, 60.0 * index as f64);

        if let Some(mut card) = self.build_plant_card(card, pos) {
            let pointer = self.map_callback(Callback::CardClick);

            card.register_callback(BehaviorType::Click, pointer);

            self.sprites.push(card);
        }
    }

    fn remove_seed_card(&mut self) {
        if self.state.scene != Scene::ChoosingCard {
            return;
        }

        let card = match self.clicked_left_card() {
            Some(card) => card,
            None => return,
        };
        let sprite_type = SpriteType::from_str(&card);

        self.selected_seeds.retain(|name| *name != card);
        self.mark_seed_selected(&card, false);
        self.sprites.retain(|sprite| {
            let is_left_card = sprite
                .get_draw_info()
                .map(|info| info.pos.left < 100.0)
                .unwrap_or(false);

            !(is_left_card && sprite.name() == sprite_type)
        });
        self.layout_plant_cards();
    }

    fn reset_card_select(&mut self) {
        if self.state.scene != Scene::ChoosingCard {
            return;
        }

        let selected_seeds = self.selected_seeds.clone();
        let card_types: Vec<SpriteType> = self
            .cur_level
            .plant_cards
            .iter()
            .map(|card| SpriteType::from_str(card))
            .collect();

        selected_seeds
            .iter()
            .for_each(|card| self.mark_seed_selected(card, false));

        self.selected_seeds.clear();
        self.sprites.retain(|sprite| {
            let is_left_card = sprite
                .get_draw_info()
                .map(|info| info.pos.left < 100.0)
                .unwrap_or(false);

            !(is_left_card && card_types.contains(&sprite.name()))
        });
    }

    fn mark_seed_selected(&mut self, card: &str, selected: bool) {
        let sprite_type = SpriteType::from_str(card);

        for sprite in &mut self.sprites {
            let is_seed = sprite
                .get_draw_info()
                .map(|info| info.pos.top >= 100.0)
                .unwrap_or(false);

            if sprite.name() == sprite_type && is_seed {
                sprite.sprite.get_artist().goto(match selected {
                    true => 1,
                    false => 0,
                });

                break;
            }
        }
    }

    fn layout_plant_cards(&mut self) {
        let card_types: Vec<SpriteType> = self
            .selected_seeds
            .iter()
            .map(|card| SpriteType::from_str(card))
            .collect();
        let mut index = 0;

        for sprite in &mut self.sprites {
            let is_left_card = sprite
                .get_draw_info()
                .map(|info| info.pos.left < 100.0)
                .unwrap_or(false);

            if is_left_card && card_types.contains(&sprite.name()) {
                sprite.update_draw_info(Some(Pos::new(0.0, 60.0 * index as f64)), None);
                index += 1;
            }
        }
    }

    fn clicked_seed(&self) -> Option<String> {
        self.cur_level
            .plant_cards
            .iter()
            .find(|card| {
                let sprite_type = SpriteType::from_str(card);

                self.sprites.iter().any(|sprite| {
                    let is_seed = sprite
                        .get_draw_info()
                        .map(|info| info.pos.top >= 100.0)
                        .unwrap_or(false);

                    sprite.is_clicked() && sprite.name() == sprite_type && is_seed
                })
            })
            .cloned()
    }

    fn clicked_left_card(&self) -> Option<String> {
        self.cur_level
            .plant_cards
            .iter()
            .find(|card| {
                let sprite_type = SpriteType::from_str(card);

                self.sprites.iter().any(|sprite| {
                    let is_left_card = sprite
                        .get_draw_info()
                        .map(|info| info.pos.left < 100.0)
                        .unwrap_or(false);

                    sprite.is_clicked() && sprite.name() == sprite_type && is_left_card
                })
            })
            .cloned()
    }

    fn battle_setup(&mut self) {
        if self.state.scene != Scene::ChoosingCard || self.selected_seeds.is_empty() {
            return;
        }

        let card_types: Vec<SpriteType> = self
            .cur_level
            .plant_cards
            .iter()
            .map(|card| SpriteType::from_str(card))
            .collect();

        self.state.selected_card = true;
        self.state.scene = Scene::LevelPrepare;

        self.sprites.retain(|sprite| {
            !matches!(
                sprite.name(),
                SpriteType::Interface(Interface::SeedChooserBackground)
                    | SpriteType::Interface(Interface::SelectCardButton)
            ) && !card_types.contains(&sprite.name())
        });

        self.create_plant_card_left();

        if let Some(sun_back) = self.find_sprite(SpriteType::Interface(Interface::SunBack)) {
            sun_back.update_draw_info(Some(Pos::new(100.0, 0.0)), None);
        }

        self.toggle_behaviors(&vec![BehaviorType::Scroll], true);
    }

    fn start_battle(&mut self) {
        if self.state.scene != Scene::LevelPrepare || !self.state.selected_card {
            return;
        }

        self.state.scene = Scene::Battle;
        self.battle_start_time = self.now;
        self.last_gc_time = self.now;
        self.last_sun_produce = self.now;
        self.wave_index = 0;
        self.bowling_nuts.clear();
        self.next_bowl_time = self.now + 3000.0;

        if self.cur_level.bowling {
            // 坚果保龄球关卡不需要植物
            self.bowl_ready = 1;
        } else {
            self.create_plants();
        }

        if self.cur_level.conveyor {
            self.fill_conveyor();
            self.next_conveyor_time = self.now + 4000.0;
        }

        match self.cur_level.waves.is_empty() {
            true => {
                self.create_zombies();
                self.next_wave_time = f64::INFINITY;
            }
            false => {
                // 波次按关卡配置的时间轴刷新
                self.next_wave_time =
                    self.battle_start_time + self.cur_level.waves[0].delay;
            }
        }

        self.toggle_behaviors(
            &vec![
                BehaviorType::Cycle,
                BehaviorType::Walk,
                BehaviorType::Switch,
                BehaviorType::Collision,
                BehaviorType::Interval,
            ],
            true,
        );
    }

    fn spawn_zombies(&mut self, zombies: &Vec<LocInfo>) {
        let mut sprites = LevelScene::zombies(&self.builder, zombies);

        for sprite in &mut sprites {
            sprite.toggle_behaviors(
                &vec![
                    BehaviorType::Cycle,
                    BehaviorType::Walk,
                    BehaviorType::Switch,
                    BehaviorType::Collision,
                ],
                true,
                self.now,
            );
        }

        self.sprites.extend(sprites);
    }

    fn update_mowers(&mut self, dt: f64) {
        let mut mowers: Vec<(usize, usize, f64, f64)> = vec![];

        for (index, sprite) in self.sprites.iter().enumerate() {
            if sprite.name() != SpriteType::Interface(Interface::LawnCleaner) {
                continue;
            }

            if let Some(info) = sprite.get_draw_info() {
                mowers.push((index, sprite.get_loc().0, info.pos.left, info.pos.top));
            }
        }

        for (index, row, left, top) in &mowers {
            if *left > 66.0 {
                continue;
            }

            let threat = self.sprites.iter().any(|zombie| {
                zombie.is_visible()
                    && matches!(zombie.name(), SpriteType::Zombie(_))
                    && zombie.get_loc().0 == *row
                    && zombie
                        .get_draw_info()
                        .map(|info| info.pos.left < 100.0)
                        .unwrap_or(false)
            });

            if threat {
                self.sprites[*index].update_draw_info(Some(Pos::new(72.0, *top)), None);
            }
        }

        for (index, row, left, top) in mowers {
            if left <= 66.0 {
                continue;
            }

            let new_left = left + 520.0 * dt;

            self.sprites[index].update_draw_info(Some(Pos::new(new_left, top)), None);

            let targets: Vec<usize> = self
                .sprites
                .iter()
                .enumerate()
                .filter_map(|(zombie_index, zombie)| {
                    if !zombie.is_visible()
                        || !matches!(zombie.name(), SpriteType::Zombie(_))
                        || zombie.get_loc().0 != row
                    {
                        return None;
                    }

                    let zombie_left = zombie.get_draw_info()?.pos.left;

                    match zombie_left >= new_left - 20.0 && zombie_left <= new_left + 120.0 {
                        true => Some(zombie_index),
                        false => None,
                    }
                })
                .collect();

            for zombie_index in targets {
                self.sprites[zombie_index].sprite.die(self.now);
            }

            if new_left > 920.0 {
                self.sprites[index].toggle();
            }
        }
    }

    fn fill_conveyor(&mut self) {
        while self.selected_seeds.len() < 6 {
            let count = self.cur_level.plant_cards.len();

            if count == 0 {
                break;
            }

            let index = get_random_int(0.0, (count - 1) as f64) as usize;
            let card = self.cur_level.plant_cards[index].clone();

            self.selected_seeds.push(card.clone());
            self.add_plant_card(self.selected_seeds.len() - 1, &card);
        }
    }

    fn refill_conveyor(&mut self) {
        if self.now < self.next_conveyor_time {
            return;
        }

        self.next_conveyor_time = self.now + 4000.0;

        if self.selected_seeds.len() < 6 {
            self.fill_conveyor();
        }
    }

    fn spawn_bowling_nut(&mut self, row: usize) {
        let explode = get_random_int(0.0, 99.0) < 15.0;
        let pos = Pos::new(100.0, crate::data::ROW_Y_COORD[row] + 10.0);
        let mut nuts = self
            .builder
            .from_name_and_pos("plant", "WallNut", vec![pos]);

        if let Some(sprite) = nuts.pop() {
            self.bowling_nuts.push(BowlingNut {
                sprite,
                row,
                x: 100.0,
                explode,
            });
        }
    }

    fn handle_bowling_click(&mut self, x: f64, y: f64) {
        for index in 0..self.bowl_ready.min(2) {
            let center_x = 600.0 + index as f64 * 80.0;

            if (x - center_x).abs() <= 26.0 && (y - 32.0).abs() <= 26.0 {
                self.bowl_selected = true;

                return;
            }
        }

        if !self.bowl_selected {
            return;
        }

        let row = Loc::get_row_by_y(y);

        if row < self.cur_level.lanes && x > 90.0 {
            self.spawn_bowling_nut(row);
            self.bowl_ready = self.bowl_ready.saturating_sub(1);
        }

        self.bowl_selected = false;
    }

    fn update_bowling(&mut self, dt: f64) {
        if self.bowl_ready < 2 && self.now > self.next_bowl_time {
            self.bowl_ready += 1;
            self.next_bowl_time = self.now + 3000.0;
        }

        let mut remove_nuts: Vec<usize> = vec![];

        for nut_index in 0..self.bowling_nuts.len() {
            let (row, x) = {
                let nut = &self.bowling_nuts[nut_index];

                (nut.row, nut.x)
            };
            let new_x = x + 420.0 * dt;

            self.bowling_nuts[nut_index].x = new_x;

            let top = self.bowling_nuts[nut_index]
                .sprite
                .get_draw_info()
                .map(|info| info.pos.top)
                .unwrap_or(0.0);

            self.bowling_nuts[nut_index]
                .sprite
                .update_draw_info(Some(Pos::new(new_x, top)), None);

            let mut targets: Vec<usize> = vec![];

            for (zombie_index, zombie) in self.sprites.iter().enumerate() {
                if !zombie.is_visible()
                    || zombie.is_dying()
                    || !matches!(zombie.name(), SpriteType::Zombie(_))
                    || zombie.get_loc().0 != row
                {
                    continue;
                }

                let zombie_center = zombie
                    .get_draw_info()
                    .map(|info| info.pos.left + 40.0)
                    .unwrap_or(-999.0);

                if zombie_center >= new_x && zombie_center <= new_x + 120.0 {
                    targets.push(zombie_index);
                }
            }

            for zombie_index in &targets {
                self.sprites[*zombie_index].sprite.die(self.now);
            }

            let explode = self.bowling_nuts[nut_index].explode;

            if (explode && !targets.is_empty()) || new_x > 950.0 {
                remove_nuts.push(nut_index);
            }
        }

        for index in remove_nuts.into_iter().rev() {
            self.bowling_nuts.remove(index);
        }
    }

    fn spawn_due_waves(&mut self) {
        while self.wave_index < self.cur_level.waves.len() {
            let wave = &self.cur_level.waves[self.wave_index];

            if self.now < self.next_wave_time {
                break;
            }

            let zombies = wave.zombies.clone();
            let is_flag = wave.is_flag;

            self.spawn_zombies(&zombies);
            self.wave_index += 1;

            if is_flag {
                self.wave_banner_until = self.now + 2500.0;
            }

            if let Some(next) = self.cur_level.waves.get(self.wave_index) {
                self.next_wave_time = self.battle_start_time + next.delay;
            } else {
                self.next_wave_time = f64::INFINITY;
            }
        }
    }

    fn level_clear(&mut self) {
        self.state.scene = Scene::LevelClear;

        if let Some(result) = self.level_results.get_mut(self.cur_level_index) {
            *result = true;
        }

        self.stop_battle_behaviors();
    }

    fn game_over(&mut self) {
        self.state.scene = Scene::GameOver;

        self.stop_battle_behaviors();
        self.sprites.extend(LevelScene::zombies_won(&self.builder));
    }

    fn stop_battle_behaviors(&mut self) {
        self.toggle_behaviors(
            &vec![
                BehaviorType::Cycle,
                BehaviorType::Walk,
                BehaviorType::Switch,
                BehaviorType::Collision,
                BehaviorType::Interval,
                BehaviorType::Frequency,
                BehaviorType::Scroll,
                BehaviorType::Drag,
                BehaviorType::Click,
            ],
            false,
        );
    }

    /* 种植 */
    fn card_click(&mut self) {
        match self.state.scene {
            Scene::ChoosingCard => self.remove_seed_card(),
            Scene::Battle => self.start_plant_drag(),
            _ => (),
        }
    }

    fn start_plant_drag(&mut self) {
        let card = match self.clicked_left_card() {
            Some(card) => card,
            None => return,
        };

        if self.pending_seed.is_some() || !self.pressed.get() {
            self.clear_clicked();

            return;
        }

        let ready = self.card_ready.get(&card).copied().unwrap_or(0.0);

        if self.now < ready {
            self.clear_clicked();

            return;
        }

        if self.sun < self.plant_cost(&card) {
            self.clear_clicked();
            log!("阳光不足");

            return;
        }

        let mut plants =
            self.builder
                .from_name_and_pos("plant", plant_sprite_name(&card), vec![self.cur_pos.get()]);

        if plants.is_empty() {
            self.clear_clicked();

            return;
        }

        let mut plant = plants.remove(0);

        plant.preview = true;
        plant.behaviors.push(Box::new(DragBehavior::new()));
        plant.toggle_behaviors(&vec![BehaviorType::Drag], true, self.now);
        self.sprites.push(plant);
        self.pending_seed = Some(card);

        for sprite in &mut self.sprites {
            sprite.sprite.set_clicked(false);
        }

        if let Some(preview) = self.sprites.iter_mut().find(|sprite| sprite.preview) {
            preview.sprite.set_clicked(true);
        }
    }

    fn finish_plant_drag(&mut self) {
        let card = match self.pending_seed.take() {
            Some(card) => card,
            None => return,
        };
        let index = match self.sprites.iter().position(|sprite| sprite.preview) {
            Some(index) => index,
            None => return,
        };

        let (row, col) = Loc::get_row_col_by_pos(&self.cur_pos.get());
        let valid_loc = row < self.cur_level.lanes && col < 11;
        let occupied = valid_loc
            && self.sprites.iter().any(|sprite| {
                !sprite.preview
                    && matches!(sprite.name(), SpriteType::Plant(_))
                    && sprite.get_loc() == (row, col)
            });
        let affordable = self.sun >= self.plant_cost(&card);

        if !valid_loc || occupied || !affordable {
            self.sprites.remove(index);

            return;
        }

        let cell = match self.sprites[index].get_read_artist().get_current_cell() {
            Some(cell) => *cell,
            None => {
                self.sprites.remove(index);

                return;
            }
        };
        let pos = Loc::put_on_cell_bottom(row, col, cell.width, cell.height);
        let preview = &mut self.sprites[index];

        preview.preview = false;
        preview.update_loc(row, col);
        preview.update_draw_info(Some(pos), None);
        preview.sprite.set_clicked(false);
        preview
            .behaviors
            .retain(|behavior| behavior.name() != BehaviorType::Drag);
        preview.toggle_behaviors(
            &vec![
                BehaviorType::Cycle,
                BehaviorType::Interval,
                BehaviorType::Switch,
            ],
            true,
            self.now,
        );
        preview.sprite.set_planted_time(self.now);

        self.sun -= self.plant_cost(&card);
        let cooldown = self.plant_cooldown(&card);

        if self.cur_level.conveyor {
            // 传送带关卡：用掉一张卡后移除，稍后补充
            self.selected_seeds.retain(|name| *name != card);

            let sprite_type = SpriteType::from_str(&card);
            let left_card = self.sprites.iter().position(|sprite| {
                sprite.name() == sprite_type
                    && sprite
                        .get_draw_info()
                        .map(|info| info.pos.left < 100.0)
                        .unwrap_or(false)
            });

            if let Some(index) = left_card {
                self.sprites.remove(index);
            }
        } else {
            self.card_ready.insert(card, self.now + cooldown);
        }
    }

    /* 战斗逻辑 */
    fn before_update(&mut self) {
        let mut sun_poss: Vec<Pos> = vec![];
        let mut bullet_poss: Vec<(Pos, (usize, usize), SpriteType)> = vec![];

        for sprite in &mut self.sprites {
            match sprite.name() {
                SpriteType::Plant(Plant::SunFlower1) => {
                    let gened = sprite.sprite.get_gen_sun_flag();

                    if gened {
                        sun_poss.push(PlantSprite::get_sun_pos(&sprite.sprite));

                        sprite.sprite.set_gen_sun_flag(false);
                    }
                }
                SpriteType::Plant(Plant::Peashooter)
                | SpriteType::Plant(Plant::SnowPea)
                | SpriteType::Plant(Plant::Repeater) => {
                    let shoot = sprite.sprite.get_shoot();

                    if shoot {
                        bullet_poss.push((
                            PlantSprite::get_bullet_pos(&sprite.sprite).0,
                            sprite.get_loc(),
                            sprite.name(),
                        ));

                        sprite.sprite.set_shoot(false);
                    }
                }
                _ => (),
            }
        }

        for sun_pos in &sun_poss {
            self.drop_sun(Some(sun_pos));
            self.state.cur_sun += 1;
        }

        for (pos, loc, sprite_type) in &bullet_poss {
            self.shoot(*pos, *loc, sprite_type)
        }
    }

    fn shoot(&mut self, pos: Pos, loc: (usize, usize), sprite_type: &SpriteType) {
        let bullet = match sprite_type {
            SpriteType::Plant(Plant::Peashooter) => Some("PB00"),
            SpriteType::Plant(Plant::SnowPea) => Some("PB100"),
            SpriteType::Plant(Plant::Repeater) => Some("PB00"),
            _ => None,
        };

        if let Some(bullet) = bullet {
            let mut bullet_sprite = self
                .builder
                .from_name_and_pos("plant", bullet, vec![pos, Pos::new(pos.left, pos.top)]);

            // 双发射手一次发射两颗豌豆
            if sprite_type == &SpriteType::Plant(Plant::Repeater) {
                for (index, item) in bullet_sprite.iter_mut().enumerate() {
                    item.update_draw_info(Some(Pos::new(pos.left - index as f64 * 22.0, pos.top)), None);
                }
            } else {
                bullet_sprite.truncate(1);
            }

            for bullet in &mut bullet_sprite {
                bullet.update_loc(loc.0, 99);
                bullet.toggle_behaviors(&vec![BehaviorType::Walk], true, self.now);
            }

            self.sprites.extend(bullet_sprite);
        }
    }

    fn update_zombie_attacks(&mut self, dt: f64) {
        let mut attacks: Vec<(usize, f64)> = vec![];

        for zombie_index in 0..self.sprites.len() {
            let zombie = &self.sprites[zombie_index];

            if !zombie.is_visible()
                || !matches!(zombie.name(), SpriteType::Zombie(_))
                || zombie.is_dying()
                || !zombie.is_collision()
            {
                continue;
            }

            if let Some(target) = self.attacked_plant_index(zombie_index) {
                let attack = zombie.sprite.get_attack();

                match attacks.iter_mut().find(|(index, _)| *index == target) {
                    Some((_, damage)) => *damage += attack * dt,
                    None => attacks.push((target, attack * dt)),
                }
            }
        }

        let mut dead: Vec<usize> = vec![];

        for (index, damage) in attacks {
            let life = self.sprites[index].sprite.get_life() - damage;

            self.sprites[index].sprite.set_hurt(self.now);

            if life <= 0.0 {
                dead.push(index);
            } else {
                self.sprites[index].sprite.set_life(life);
            }
        }

        dead.sort_unstable();
        dead.dedup();

        for index in dead.into_iter().rev() {
            self.sprites.remove(index);
        }
    }

    /// 找到僵尸正在啃食的植物（按实际矩形碰撞判断，而不是按格子编号）
    fn attacked_plant_index(&self, zombie_index: usize) -> Option<usize> {
        let zombie = &self.sprites[zombie_index];
        let zombie_info = zombie.get_draw_info()?;
        let row = zombie.get_loc().0;
        let collision_left = zombie_info.pos.left + 30.0;

        self.sprites.iter().enumerate().find_map(|(index, plant)| {
            if !plant.is_visible()
                || plant.preview
                || !matches!(plant.name(), SpriteType::Plant(_))
            {
                return None;
            }

            let (plant_row, plant_col) = plant.get_loc();

            // 子弹卡片等 loc 为 (99, 99)，不参与啃食
            if plant_row != row || plant_col >= 90 {
                return None;
            }

            let info = plant.get_draw_info()?;
            let cell = plant.get_read_artist().get_current_cell()?;

            match collision_left >= info.pos.left && collision_left <= info.pos.left + cell.width {
                true => Some(index),
                false => None,
            }
        })
    }

    fn update_bullets(&mut self) {
        let mut bullets: Vec<(usize, f64, f64, usize, bool)> = vec![];
        let mut zombies: Vec<(usize, f64, f64, usize)> = vec![];

        for (index, sprite) in self.sprites.iter().enumerate() {
            if !sprite.is_visible() {
                continue;
            }

            match sprite.name() {
                SpriteType::Plant(Plant::PB00) | SpriteType::Plant(Plant::PB100) => {
                    let is_slow = sprite.name() == SpriteType::Plant(Plant::PB100);

                    if let (Some(info), Some(cell)) = (
                        sprite.get_draw_info(),
                        sprite.get_read_artist().get_current_cell(),
                    ) {
                        bullets.push((
                            index,
                            info.pos.left,
                            info.pos.left + cell.width,
                            sprite.get_loc().0,
                            is_slow,
                        ));
                    }
                }
                SpriteType::Zombie(_) => {
                    if sprite.is_dying() {
                        continue;
                    }

                    if let (Some(info), Some(cell)) = (
                        sprite.get_draw_info(),
                        sprite.get_read_artist().get_current_cell(),
                    ) {
                        zombies.push((
                            index,
                            info.pos.left,
                            info.pos.left + cell.width,
                            sprite.get_loc().0,
                        ));
                    }
                }
                _ => (),
            }
        }

        let mut remove: Vec<usize> = vec![];
        let mut damage: Vec<(usize, f64, bool)> = vec![];

        for (bullet_index, bullet_left, bullet_right, bullet_row, is_slow) in &bullets {
            let hit = zombies.iter().find(|(_, left, right, row)| {
                row == bullet_row && bullet_left < right && bullet_right > left
            });

            if let Some((zombie_index, ..)) = hit {
                remove.push(*bullet_index);

                match damage.iter_mut().find(|(index, _, _)| index == zombie_index) {
                    Some((_, value, slow)) => {
                        *value += BULLET_DAMAGE;
                        *slow = *slow || *is_slow;
                    }
                    None => damage.push((*zombie_index, BULLET_DAMAGE, *is_slow)),
                }
            }
        }

        for (index, value, is_slow) in damage {
            let life = self.sprites[index].sprite.get_life() - value;

            self.sprites[index].sprite.set_hurt(self.now);

            if is_slow {
                self.sprites[index].sprite.slow(self.now + 3000.0);
            }

            if life <= 0.0 {
                self.sprites[index].sprite.die(self.now);
            } else {
                self.sprites[index].sprite.set_life(life);
            }
        }

        remove.sort_unstable();
        remove.dedup();

        for index in remove.into_iter().rev() {
            self.sprites.remove(index);
        }
    }

    fn remove_dead_zombies(&mut self) {
        let remove: Vec<usize> = self
            .sprites
            .iter()
            .enumerate()
            .filter_map(|(index, sprite)| match sprite.sprite.should_remove(self.now) {
                true => Some(index),
                false => None,
            })
            .collect();

        for index in remove.into_iter().rev() {
            self.sprites.remove(index);
        }
    }

    fn update_vaulting(&mut self) {
        let mut vaults: Vec<(usize, f64)> = vec![];

        for (zombie_index, zombie) in self.sprites.iter().enumerate() {
            if zombie.is_dying() || !zombie.is_collision() || !zombie.sprite.can_vault() {
                continue;
            }

            if let Some(plant_index) = self.attacked_plant_index(zombie_index) {
                if let Some(plant_info) = self.sprites[plant_index].get_draw_info() {
                    vaults.push((zombie_index, plant_info.pos.left - 60.0));
                }
            }
        }

        for (zombie_index, new_left) in vaults {
            if let Some(info) = self.sprites[zombie_index].get_draw_info() {
                let top = info.pos.top;

                self.sprites[zombie_index].update_draw_info(Some(Pos::new(new_left, top)), None);
            }

            self.sprites[zombie_index].sprite.do_vault();
        }
    }

    fn update_plant_specials(&mut self) {
        let mut explode: Vec<usize> = vec![];
        let mut arm: Vec<usize> = vec![];
        let mut chomp: Vec<(usize, usize)> = vec![];

        for index in 0..self.sprites.len() {
            let (row, col) = self.sprites[index].get_loc();

            match self.sprites[index].name() {
                SpriteType::Plant(Plant::CherryBomb) => {
                    let stats = self.sprites[index].sprite.stats();

                    if stats.explode_delay > 0.0
                        && self.now - self.sprites[index].sprite.planted_time() >= stats.explode_delay
                    {
                        explode.push(index);
                    }
                }
                SpriteType::Plant(Plant::PotatoMine) => {
                    let stats = self.sprites[index].sprite.stats();

                    if !self.sprites[index].sprite.is_armed() {
                        if stats.arm_delay > 0.0
                            && self.now - self.sprites[index].sprite.planted_time()
                                >= stats.arm_delay
                        {
                            arm.push(index);
                        }
                    } else if self.zombie_in_range(row, col, 0).is_some() {
                        explode.push(index);
                    }
                }
                SpriteType::Plant(Plant::Chomper) => {
                    if self.now >= self.sprites[index].sprite.next_action_time() {
                        if let Some(zombie) = self.zombie_in_range(row, col, 1) {
                            chomp.push((index, zombie));
                        }
                    }
                }
                _ => (),
            }
        }

        for index in arm {
            self.sprites[index].sprite.set_armed(true);
        }

        for (plant_index, zombie_index) in chomp {
            let chew_time = self.sprites[plant_index].sprite.stats().chew_time;

            self.sprites[zombie_index].sprite.die(self.now);
            self.sprites[plant_index].sprite.set_next_action_time(self.now + chew_time);
        }

        self.explode_plants(explode);
    }

    fn explode_plants(&mut self, plants: Vec<usize>) {
        if plants.is_empty() {
            return;
        }

        let mut explode = plants;

        explode.sort_unstable();
        explode.dedup();

        let mut targets: Vec<usize> = vec![];

        for &plant_index in &explode {
            let (row, col) = self.sprites[plant_index].get_loc();

            for (zombie_index, zombie) in self.sprites.iter().enumerate() {
                if !zombie.is_visible()
                    || zombie.is_dying()
                    || !matches!(zombie.name(), SpriteType::Zombie(_))
                {
                    continue;
                }

                let (zombie_row, zombie_col) = zombie.get_loc();

                if zombie_row.abs_diff(row) <= 1 && zombie_col.abs_diff(col) <= 1 {
                    targets.push(zombie_index);
                }
            }
        }

        targets.sort_unstable();
        targets.dedup();

        for index in targets {
            self.sprites[index].sprite.die(self.now);
        }

        for index in explode.into_iter().rev() {
            self.sprites.remove(index);
        }
    }

    fn zombie_in_range(&self, row: usize, col: usize, ahead: usize) -> Option<usize> {
        self.sprites.iter().position(|sprite| {
            if !sprite.is_visible()
                || sprite.is_dying()
                || !matches!(sprite.name(), SpriteType::Zombie(_))
            {
                return false;
            }

            let (zombie_row, zombie_col) = sprite.get_loc();

            zombie_row == row && zombie_col >= col && zombie_col <= col + ahead
        })
    }

    fn check_battle_result(&mut self) {
        let mut mower_rows = vec![false; 5];

        for sprite in &self.sprites {
            if sprite.name() == SpriteType::Interface(Interface::LawnCleaner) && sprite.is_visible() {
                let row = sprite.get_loc().0;

                if row < mower_rows.len() {
                    mower_rows[row] = true;
                }
            }
        }

        let reached_house = self.sprites.iter().any(|sprite| {
            if !sprite.is_visible() || !matches!(sprite.name(), SpriteType::Zombie(_)) {
                return false;
            }

            let row = sprite.get_loc().0;
            let at_house = sprite
                .get_draw_info()
                .map(|info| info.pos.left < 60.0)
                .unwrap_or(false);

            at_house && !mower_rows.get(row).copied().unwrap_or(false)
        });

        if reached_house {
            self.game_over();

            return;
        }

        let has_zombie = self
            .sprites
            .iter()
            .any(|sprite| sprite.is_visible() && matches!(sprite.name(), SpriteType::Zombie(_)));
        let waves_finished = self.cur_level.waves.is_empty()
            || self.wave_index >= self.cur_level.waves.len();

        if waves_finished && !has_zombie && self.now - self.battle_start_time > 1500.0 {
            self.level_clear();
        }
    }

    fn produce_free_sun(&mut self) {
        if self.cur_level.conveyor || self.cur_level.bowling {
            return;
        }

        if self.now - self.last_gc_time <= self.sun_produce_rate {
            return;
        }

        self.last_gc_time = self.now;

        if self.state.cur_sun < self.state.max_sun {
            self.drop_sun(None);
            self.state.cur_sun += 1;
        }

        self.gc();
    }

    fn collect_sun(&mut self) {
        let index = self.sprites.iter().position(|sprite| {
            sprite.name() == SpriteType::Interface(Interface::Sun) && sprite.is_clicked()
        });

        if let Some(index) = index {
            self.sprites.remove(index);
            self.sun += SUN_VALUE;

            if self.state.cur_sun > 0 {
                self.state.cur_sun -= 1;
            }
        }
    }

    fn drop_sun(&mut self, pos: Option<&Pos>) {
        let mut sun = LevelScene::drop_sun(&self.builder, pos);

        sun[0].toggle_behaviors(
            &vec![BehaviorType::Cycle, BehaviorType::Walk],
            true,
            self.now,
        );

        self.register_callback(
            &mut sun,
            SpriteType::Interface(Interface::Sun),
            BehaviorType::Click,
            Callback::CollectSun,
        );

        self.sprites.extend(sun);
    }

    /* 回调 */
    fn map_callback(&mut self, callback: Callback) -> ErasedFnPointer {
        let pointer = match callback {
            Callback::ShowReady => ErasedFnPointer::from_associated(self, Game::queue_show_ready),
            Callback::TurnToLevelSelectScene => {
                ErasedFnPointer::from_associated(self, Game::queue_turn_to_level_select_scene)
            }
            Callback::ChoosePlantCard => {
                ErasedFnPointer::from_associated(self, Game::queue_choose_plant_card)
            }
            Callback::BattleSetup => {
                ErasedFnPointer::from_associated(self, Game::queue_battle_setup)
            }
            Callback::ResetCardSelect => {
                ErasedFnPointer::from_associated(self, Game::queue_reset_card_select)
            }
            Callback::SelectPlantSeed => {
                ErasedFnPointer::from_associated(self, Game::queue_select_plant_seed)
            }
            Callback::CardClick => ErasedFnPointer::from_associated(self, Game::queue_card_click),
            Callback::StartBattle => {
                ErasedFnPointer::from_associated(self, Game::queue_start_battle)
            }
            Callback::CollectSun => {
                ErasedFnPointer::from_associated(self, Game::queue_collect_sun)
            }
        };

        return pointer;
    }

    fn queue_show_ready(&mut self) {
        self.pending_callbacks.push(Callback::ShowReady);
    }

    fn queue_turn_to_level_select_scene(&mut self) {
        self.pending_callbacks
            .push(Callback::TurnToLevelSelectScene);
    }

    fn queue_choose_plant_card(&mut self) {
        self.pending_callbacks.push(Callback::ChoosePlantCard);
    }

    fn queue_battle_setup(&mut self) {
        self.pending_callbacks.push(Callback::BattleSetup);
    }

    fn queue_reset_card_select(&mut self) {
        self.pending_callbacks.push(Callback::ResetCardSelect);
    }

    fn queue_select_plant_seed(&mut self) {
        self.pending_callbacks.push(Callback::SelectPlantSeed);
    }

    fn queue_card_click(&mut self) {
        self.pending_callbacks.push(Callback::CardClick);
    }

    fn queue_start_battle(&mut self) {
        self.pending_callbacks.push(Callback::StartBattle);
    }

    fn queue_collect_sun(&mut self) {
        self.pending_callbacks.push(Callback::CollectSun);
    }

    fn process_callbacks(&mut self) {
        while let Some(callback) = self.pending_callbacks.pop() {
            match callback {
                Callback::ShowReady => self.show_ready(),
                Callback::TurnToLevelSelectScene => self.turn_to_level_select_scene(),
                Callback::ChoosePlantCard => self.choose_plant_card(),
                Callback::BattleSetup => self.battle_setup(),
                Callback::ResetCardSelect => self.reset_card_select(),
                Callback::SelectPlantSeed => self.select_plant_seed(),
                Callback::CardClick => self.card_click(),
                Callback::StartBattle => self.start_battle(),
                Callback::CollectSun => self.collect_sun(),
            }
        }
    }

    fn register_callbacks(
        &mut self,
        sprites: &mut Vec<SpriteWrap>,
        sprite_type: SpriteType,
        behavior_type: BehaviorType,
        callbacks: &Vec<Callback>,
    ) {
        let behaviors = SpriteWrap::find_sprite_behaviors(sprites, sprite_type, behavior_type);
        let mut i: usize = 0;

        for behavior in behaviors {
            let callback = match callbacks.get(i) {
                Some(callback) => callback,
                None => &callbacks[0],
            };
            let pointer = self.map_callback(*callback);

            behavior.set_cb(pointer);
            i += 1;
        }
    }

    fn register_callback(
        &mut self,
        sprites: &mut Vec<SpriteWrap>,
        sprite_type: SpriteType,
        behavior_type: BehaviorType,
        callback: Callback,
    ) {
        let behavior = SpriteWrap::find_sprite_behavior(sprites, sprite_type, behavior_type);

        if let Some(behavior) = behavior {
            let pointer = self.map_callback(callback);

            behavior.set_cb(pointer);
        }
    }

    /* 事件 */
    pub fn dispatch_event(&mut self, name: Event, event: MouseEvent) {
        let pressed = self.pressed.clone();
        let dragging = self.dragging.clone();
        let cur_pos = self.cur_pos.clone();
        let x = event.offset_x() as f64;
        let y = event.offset_y() as f64;

        cur_pos.set(Pos::new(x, y));

        match name {
            Event::Mousedown => {
                pressed.set(true);

                if self.handle_scene_click(x, y) {
                    return;
                }

                self.clear_clicked();
                self.mousedonw_handler(x, y);
            }

            Event::Mouseup => {
                if self.state.scene == Scene::Battle && self.pending_seed.is_some() {
                    self.finish_plant_drag();
                }

                if self.state.selected_card && pressed.get() && dragging.get() && self.shovel_back()
                {
                    self.shovel_plant();
                }

                pressed.set(false);
                dragging.set(false);

                self.mouseup_handler(x, y);
            }

            Event::Mouseenter => {
                self.enter.set(true);
                self.mouseenter_handler(x, y);
            }

            Event::Mouseleave => {
                self.enter.set(false);
                self.mouseleave_handler(x, y);
            }

            Event::Mousemove => {
                if pressed.get() {
                    if !dragging.get() {
                        self.toggle_behaviors(&vec![BehaviorType::Drag], true);
                    }

                    dragging.set(true);
                }

                self.mousemove_handler(x, y);
            }
        };
    }

    fn handle_scene_click(&mut self, x: f64, y: f64) -> bool {
        match self.state.scene {
            Scene::LevelSelect => {
                match LevelSelectScene::hit_test(x, y, self.level_data.len()) {
                    LevelSelectAction::SelectLevel(index) => self.start_level(index),
                    LevelSelectAction::Back => self.create_home_scene(),
                    LevelSelectAction::None => (),
                }

                true
            }
            Scene::Battle if self.cur_level.bowling => {
                self.handle_bowling_click(x, y);

                true
            }
            Scene::LevelClear | Scene::GameOver => {
                self.goto_level_select();

                true
            }
            _ => false,
        }
    }

    fn clear_clicked(&mut self) {
        for sprite in &mut self.sprites {
            sprite.sprite.set_clicked(false);
        }
    }

    fn mousedonw_handler(&mut self, _x: f64, _y: f64) {
        self.toggle_behaviors(&vec![BehaviorType::Click], true);
    }

    fn mouseup_handler(&mut self, _x: f64, _y: f64) {
        // Click 行为执行一次后会自行 stop；这里只停止拖拽
        self.toggle_behaviors(&vec![BehaviorType::Drag], false);
    }

    fn mousemove_handler(&mut self, _x: f64, _y: f64) {
        self.toggle_behaviors(&vec![BehaviorType::Hover], true);
    }

    fn mouseleave_handler(&mut self, _x: f64, _y: f64) {
        self.toggle_behaviors(&vec![BehaviorType::Hover], false);
    }

    fn mouseenter_handler(&mut self, _x: f64, _y: f64) {}

    fn toggle_behaviors(&mut self, behavior_types: &Vec<BehaviorType>, flag: bool) {
        for sprite in &mut self.sprites {
            sprite.toggle_behaviors(behavior_types, flag, self.now);
        }
    }

    /* 铲子 */
    fn shovel_back(&mut self) -> bool {
        let mut shovel_move = false;
        let shovel_data = self.builder.get_data("interface/Shovel");
        let shovel = self.find_sprite(SpriteType::Interface(Interface::Shovel));

        if let Some(shovel) = shovel {
            let shovel_original_pos = shovel_data.pos[0];

            shovel_move = match shovel.get_draw_info() {
                Some(draw_info) => draw_info.pos.top != 0.0,
                None => false,
            };
            shovel.update_draw_info(Some(shovel_original_pos), None);
        }

        shovel_move
    }

    fn shovel_plant(&mut self) {
        let cur_pos_loc = Loc::get_row_col_by_pos(&self.cur_pos.get());
        let remove_plant_index = self.sprites.iter().position(|sprite| {
            matches!(sprite.name(), SpriteType::Plant(_))
                && !sprite.preview
                && cur_pos_loc == sprite.get_loc()
        });

        if let Some(remove_plant_index) = remove_plant_index {
            self.sprites.remove(remove_plant_index);
        }
    }

    /* 渲染 */
    fn schedule_draw_order(&mut self) {
        self.sprites
            .sort_by(|a, b| a.get_order().cmp(&b.get_order()));
    }

    fn find_sprite(&mut self, sprite_type: SpriteType) -> Option<&mut SpriteWrap> {
        return self
            .sprites
            .iter_mut()
            .find(|sprite| sprite.name() == sprite_type);
    }

    fn gc(&mut self) {
        let remove_indexs: Vec<usize> = self
            .sprites
            .iter()
            .enumerate()
            .filter_map(|(index, sprite)| match sprite.is_visible() {
                true => None,
                false => Some(index),
            })
            .collect();

        for index in remove_indexs.into_iter().rev() {
            self.sprites.remove(index);
        }
    }

    fn draw_sprites(&self) {
        self.context.clear_rect(
            0.0,
            0.0,
            CANVAS_WIDTH as f64,
            CANVAS_HEIGHT as f64,
        );

        self.sprites
            .iter()
            .filter(|sprite| sprite.is_visible())
            .for_each(|sprite| sprite.draw(&self.context));

        match self.state.scene {
            Scene::ChoosingCard => self.draw_chooser_text(),
            Scene::LevelSelect => LevelSelectScene::draw(
                &self.context,
                &self.level_data,
                &self.level_results,
                &self.cur_pos.get(),
            ),
            Scene::LevelClear => LevelSelectScene::draw_result(&self.context, true),
            Scene::GameOver => LevelSelectScene::draw_result(&self.context, false),
            _ => (),
        }

        if matches!(self.state.scene, Scene::ChoosingCard | Scene::Battle) {
            if !self.cur_level.conveyor && !self.cur_level.bowling {
                self.draw_sun_num();
            }
            self.draw_card_info();
        }

        if self.state.scene == Scene::Battle && self.cur_level.bowling {
            self.draw_bowling();
        }

        if self.state.scene == Scene::Battle && self.now < self.wave_banner_until {
            self.draw_wave_banner();
        }
    }

    fn draw_bowling(&self) {
        self.context.save();

        for index in 0..self.bowl_ready.min(2) {
            let center_x = 600.0 + index as f64 * 80.0;

            self.context.begin_path();
            self.context.arc(center_x, 32.0, 26.0, 0.0, std::f64::consts::PI * 2.0).unwrap();
            self.context.set_fill_style_str("#b5895a");
            self.context.fill();
            self.context.set_stroke_style_str("#5a3a1a");
            self.context.stroke();
        }

        for nut in &self.bowling_nuts {
            nut.sprite.draw(&self.context);
        }

        self.context.set_text_align("center");
        self.context.set_font("18px 黑体");
        self.context.set_fill_style_str("#ffe9b0");
        self.context
            .fill_text("坚果保龄球", 450.0, 585.0)
            .unwrap();
        self.context.restore();
    }

    fn draw_wave_banner(&self) {
        self.context.save();
        self.context.set_text_align("center");
        self.context.set_font("bold 34px 黑体");
        self.context.set_fill_style_str("#8b0000");
        self.context
            .fill_text("一大波僵尸正在接近！", 450.0, 300.0)
            .unwrap();
        self.context.restore();
    }

    fn draw_card_info(&self) {
        self.context.save();
        self.context.set_text_align("right");

        for sprite in &self.sprites {
            if !matches!(sprite.name(), SpriteType::Plant(_)) {
                continue;
            }

            let info = match sprite.get_draw_info() {
                Some(info) => info,
                None => continue,
            };

            // 只处理左侧植物栏里的卡片
            if info.pos.left >= 100.0 {
                continue;
            }

            let card = match self
                .cur_level
                .plant_cards
                .iter()
                .find(|card| SpriteType::from_str(card) == sprite.name())
            {
                Some(card) => card,
                None => continue,
            };
            let data = self
                .builder
                .get_data(&format!("plant/{}", plant_sprite_name(card)));

            self.context.set_font("bold 16px 黑体");
            self.context.set_fill_style_str("#2b1a05");
            self.context
                .fill_text(&data.cost.to_string(), info.pos.left + 96.0, info.pos.top + 56.0)
                .unwrap();

            let ready = self.card_ready.get(card).copied().unwrap_or(0.0);

            if self.now < ready && data.cooldown > 0.0 {
                let ratio = ((ready - self.now) / data.cooldown).clamp(0.0, 1.0);

                self.context.set_fill_style_str("rgba(0, 0, 0, 0.55)");
                self.context
                    .fill_rect(info.pos.left, info.pos.top, 100.0, 60.0 * ratio);
            }
        }

        self.context.restore();
    }

    fn draw_chooser_text(&self) {
        self.context.save();

        self.context.set_text_align("center");
        self.context.set_font("24px 黑体");
        self.context.set_fill_style_str("#ffe9b0");
        self.context.fill_text("选择你的卡片", 332.0, 40.0).unwrap();

        self.context.set_font("18px 黑体");
        self.context.fill_text("重置", 297.0, 520.0).unwrap();
        self.context.fill_text("开始", 372.0, 520.0).unwrap();

        self.context.restore();
    }

    fn draw_sun_num(&self) {
        let num = match self.sun > 99999 {
            true => String::from("9999+"),
            false => self.sun.to_string(),
        };
        let (left, top) = self
            .sprites
            .iter()
            .find(|sprite| sprite.name() == SpriteType::Interface(Interface::SunBack))
            .and_then(|sprite| {
                sprite
                    .get_draw_info()
                    .map(|info| (info.pos.left, info.pos.top))
            })
            .unwrap_or((100.0, 0.0));

        self.context.save();
        self.context.set_font("32px 黑体");
        self.context
            .fill_text(&num, left + 38.0, top + 30.0)
            .unwrap();
        self.context.restore();
    }

    /* 主循环 */
    pub fn run(&mut self) {
        self.now = self.time_system.calculate_game_time();

        let mut dt = (self.now - self.last_update_time) / 1000.0;

        if !(0.0..=0.1).contains(&dt) {
            dt = 0.016;
        }

        self.last_update_time = self.now;

        self.fps.calc(self.now, self.time_rate);
        self.update(dt);
        self.fps.update(self.now);
    }

    fn update(&mut self, dt: f64) {
        self.process_callbacks();

        if self.state.scene == Scene::Battle {
            self.before_update();
            self.check_collision();
            self.update_vaulting();
            self.update_zombie_attacks(dt);
            self.update_plant_specials();
            self.update_bullets();
            self.remove_dead_zombies();
            self.update_mowers(dt);
            self.update_bowling(dt);

            if self.cur_level.conveyor {
                self.refill_conveyor();
            }

            self.spawn_due_waves();
            self.check_battle_result();
        }

        self.update_spirte_behaviors();
        self.draw_sprites();

        if self.state.scene == Scene::Battle {
            self.produce_free_sun();
        }
    }

    fn update_spirte_behaviors(&mut self) {
        let cur_pos = self.cur_pos.clone();
        let cur_pos = &cur_pos.get();

        for sprite in &mut self.sprites {
            sprite.update(
                self.now,
                self.fps.last_animation_frame_time,
                cur_pos,
                &self.context,
            );
        }
    }

    fn collect_collision_sprites(&self) -> Vec<&Box<dyn Update>> {
        let mut sprites: Vec<&Box<dyn Update>> = vec![];

        self.sprites
            .iter()
            .filter(|sprite| sprite.can_check_collision())
            .for_each(|sprite| sprites.push(&sprite.sprite));

        return sprites;
    }

    fn collect_candidate_sprites(&self) -> Vec<&Box<dyn Update>> {
        let mut candidate_sprites: Vec<&Box<dyn Update>> = vec![];

        self.sprites
            .iter()
            .filter(|sprite| sprite.can_candidate_for_collision())
            .for_each(|sprite| candidate_sprites.push(&sprite.sprite));

        return candidate_sprites;
    }

    fn check_collision(&self) {
        let sprites = self.collect_collision_sprites();

        if sprites.len() != 0 {
            let candidate_sprites = self.collect_candidate_sprites();

            for sprite in sprites {
                sprite.check_collision(&candidate_sprites);
            }
        }
    }

    fn plant_cost(&self, card: &str) -> u32 {
        if self.cur_level.conveyor || self.cur_level.bowling {
            return 0;
        }

        self.builder
            .get_data(&format!("plant/{}", plant_sprite_name(card)))
            .cost
    }

    fn plant_cooldown(&self, card: &str) -> f64 {
        if self.cur_level.conveyor || self.cur_level.bowling {
            return 0.0;
        }

        self.builder
            .get_data(&format!("plant/{}", plant_sprite_name(card)))
            .cooldown
    }
}

pub struct BowlingNut {
    pub sprite: SpriteWrap,
    pub row: usize,
    pub x: f64,
    pub explode: bool,
}

fn plant_sprite_name(card: &str) -> &str {
    match card {
        "SunFlower" => "SunFlower1",
        _ => card,
    }
}
