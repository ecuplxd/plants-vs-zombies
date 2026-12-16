use std::{cell::Cell, rc::Rc};

use web_sys::CanvasRenderingContext2d;

use crate::{
    artists::model::Draw,
    behavior::collision::CollisionBehavior,
    model::{SpriteType, Zombie},
    sprites::{
        model::{DrawInfo, Offset, Pos, Update},
        sprite::Sprite,
    },
};

use super::model::ZombieState;

pub struct ZombieSprite {
    life: f64,
    attack: f64,
    sprite: Sprite,
    state: Rc<Cell<ZombieState>>,
    collisioned: Rc<Cell<bool>>,
    hurt_until: f64,
    alpha: f64,
    dying: bool,
    die_time: f64,
    slow_until: f64,
    vaulted: bool,
}

impl ZombieSprite {
    pub fn new(sprite: Sprite, life: f64, attack: f64) -> ZombieSprite {
        ZombieSprite {
            life,
            attack,
            sprite,
            collisioned: Rc::new(Cell::new(false)),
            state: Rc::new(Cell::new(ZombieState::new())),
            hurt_until: 0.0,
            alpha: 1.0,
            dying: false,
            die_time: 0.0,
            slow_until: 0.0,
            vaulted: false,
        }
    }

    pub fn swtich_callback(&mut self) {}

    pub fn collision_callback(&mut self) {
        self.state.set(ZombieState {
            switch_index: 1,
            waiting: false,
            walking: false,
            attacking: true,
            dieing: false,
            died: false,
        });
    }
}

impl Update for ZombieSprite {
    fn draw(&self, context: &CanvasRenderingContext2d) {
        context.save();
        context.set_global_alpha(self.alpha);
        self.sprite.draw(context);
        context.restore();
    }

    fn get_artist(&mut self) -> &mut dyn Draw {
        self.sprite.get_artist()
    }

    fn get_draw_info(&self) -> Option<&DrawInfo> {
        Some(&self.sprite.draw_info)
    }

    fn name(&self) -> SpriteType {
        self.sprite.name
    }

    fn update_draw_info(&mut self, pos: Option<Pos>, offset: Option<Offset>) {
        self.sprite.update_draw_info(pos, offset);
    }

    fn is_visible(&self) -> bool {
        self.sprite.draw_info.visible
    }

    fn toggle(&mut self) {
        self.sprite.draw_info.visible = !self.sprite.draw_info.visible;
    }

    fn get_order(&self) -> usize {
        self.sprite.draw_info.order
    }

    fn tirgger_switch(&mut self) -> (bool, usize) {
        let ZombieState {
            walking,
            attacking,
            dieing,
            died,
            switch_index,
            ..
        } = self.state.get();

        return (walking || attacking || dieing || died, switch_index);
    }

    fn check_collision(&self, sprites: &Vec<&Box<dyn Update>>) -> bool {
        if self.dying {
            self.collisioned.set(false);

            return false;
        }

        for sprite in sprites {
            if CollisionBehavior::is_candidate_for_collision(&self.sprite, sprite)
                && CollisionBehavior::did_collide(&self.sprite, sprite)
            {
                self.collisioned.set(true);
                self.state.set(ZombieState {
                    switch_index: 1,
                    waiting: false,
                    walking: false,
                    attacking: true,
                    dieing: false,
                    died: false,
                });

                return true;
            }
        }

        self.collisioned.set(false);
        self.state.set(ZombieState {
            switch_index: 0,
            waiting: false,
            walking: true,
            attacking: false,
            dieing: false,
            died: false,
        });

        return false;
    }

    fn is_collision(&self) -> bool {
        self.collisioned.get()
    }

    fn update_loc(&mut self, row: usize, col: usize) {
        self.sprite.update_loc(row, col);
    }

    fn get_loc(&self) -> (usize, usize) {
        self.sprite.get_loc()
    }

    fn get_read_artist(&self) -> &dyn Draw {
        self.sprite.get_read_artist()
    }

    fn is_clicked(&self) -> bool {
        self.sprite.clicked
    }

    fn set_clicked(&mut self, clicked: bool) {
        self.sprite.set_clicked(clicked);
    }

    fn get_life(&self) -> f64 {
        self.life
    }

    fn set_life(&mut self, life: f64) {
        self.life = life;
    }

    fn get_attack(&self) -> f64 {
        self.attack
    }

    fn set_hurt(&mut self, now: f64) {
        self.hurt_until = now + 120.0;
    }

    fn update_hurt(&mut self, now: f64) {
        self.alpha = match self.hurt_until > 0.0 && now < self.hurt_until {
            true => 0.5,
            false => 1.0,
        };
    }

    fn die(&mut self, now: f64) {
        if self.dying {
            return;
        }

        self.life = 0.0;
        self.dying = true;
        self.die_time = now + 1200.0;
        self.collisioned.set(false);
        self.state.set(ZombieState {
            switch_index: 2,
            waiting: false,
            walking: false,
            attacking: false,
            dieing: true,
            died: false,
        });
    }

    fn is_dying(&self) -> bool {
        self.dying
    }

    fn should_remove(&self, now: f64) -> bool {
        self.dying && now >= self.die_time
    }

    fn slow(&mut self, until: f64) {
        if until > self.slow_until {
            self.slow_until = until;
        }
    }

    fn speed_factor(&self, now: f64) -> f64 {
        let mut factor = 1.0;

        if now < self.slow_until {
            factor *= 0.5;
        }

        // 报纸僵尸：报纸被打掉后暴走
        if self.sprite.name == SpriteType::Zombie(Zombie::NewspaperZombie) && self.life <= 100.0 {
            factor *= 2.0;
        }

        // 撑杆僵尸：起跳前移动更快
        if self.sprite.name == SpriteType::Zombie(Zombie::PoleVaultingZombie) && !self.vaulted {
            factor *= 1.5;
        }

        factor
    }

    fn can_vault(&self) -> bool {
        self.sprite.name == SpriteType::Zombie(Zombie::PoleVaultingZombie) && !self.vaulted
    }

    fn do_vault(&mut self) {
        self.vaulted = true;
    }
}
