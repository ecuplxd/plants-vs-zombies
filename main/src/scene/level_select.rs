use web_sys::CanvasRenderingContext2d;

use crate::{
    builder::Builder,
    model::LevelData,
    sprites::{
        model::{Offset, Pos},
        sprite_wrap::SpriteWrap,
    },
};

pub enum LevelSelectAction {
    None,
    Back,
    SelectLevel(usize),
}

pub struct LevelSelectScene;

const PANEL_LEFT: f64 = 110.0;
const PANEL_TOP: f64 = 55.0;
const PANEL_WIDTH: f64 = 680.0;
const PANEL_HEIGHT: f64 = 490.0;
const BUTTON_WIDTH: f64 = 120.0;
const BUTTON_HEIGHT: f64 = 76.0;
const BUTTON_GAP: f64 = 14.0;
const BUTTON_COLUMNS: usize = 5;
const BUTTON_TOP_OFFSET: f64 = 110.0;
const BACK_BUTTON_WIDTH: f64 = 120.0;
const BACK_BUTTON_HEIGHT: f64 = 40.0;

impl LevelSelectScene {
    pub fn create(builder: &Builder) -> Vec<SpriteWrap> {
        let mut data = builder.get_data("interface/Background1");

        data.pos = vec![Pos::new(0.0, 0.0)];
        data.offset = Offset::new(0.0, 0.0);

        return builder.create_sprite("interface", "Background1", Some(data));
    }

    pub fn button_rects(level_count: usize) -> Vec<(f64, f64, f64, f64)> {
        let mut rects = vec![];

        for index in 0..level_count {
            let row = index / BUTTON_COLUMNS;
            let col = index % BUTTON_COLUMNS;
            let left = PANEL_LEFT + 12.0 + col as f64 * (BUTTON_WIDTH + BUTTON_GAP);
            let top = PANEL_TOP + BUTTON_TOP_OFFSET + row as f64 * (BUTTON_HEIGHT + BUTTON_GAP);

            rects.push((left, top, BUTTON_WIDTH, BUTTON_HEIGHT));
        }

        return rects;
    }

    fn back_button_rect() -> (f64, f64, f64, f64) {
        (
            PANEL_LEFT + 30.0,
            PANEL_TOP + PANEL_HEIGHT - 60.0,
            BACK_BUTTON_WIDTH,
            BACK_BUTTON_HEIGHT,
        )
    }

    pub fn hit_test(x: f64, y: f64, level_count: usize) -> LevelSelectAction {
        if LevelSelectScene::is_in_rect(x, y, &LevelSelectScene::back_button_rect()) {
            return LevelSelectAction::Back;
        }

        for (index, rect) in LevelSelectScene::button_rects(level_count).iter().enumerate() {
            if LevelSelectScene::is_in_rect(x, y, rect) {
                return LevelSelectAction::SelectLevel(index);
            }
        }

        return LevelSelectAction::None;
    }

    fn is_in_rect(x: f64, y: f64, rect: &(f64, f64, f64, f64)) -> bool {
        let (left, top, width, height) = *rect;

        return x >= left && x <= left + width && y >= top && y <= top + height;
    }

    fn draw_rect(
        context: &CanvasRenderingContext2d,
        left: f64,
        top: f64,
        width: f64,
        height: f64,
        fill: &str,
        stroke: &str,
    ) {
        context.set_fill_style_str(fill);
        context.fill_rect(left, top, width, height);
        context.set_stroke_style_str(stroke);
        context.set_line_width(2.0);
        context.stroke_rect(left, top, width, height);
    }

    pub fn draw(
        context: &CanvasRenderingContext2d,
        levels: &[LevelData],
        results: &[bool],
        mouse: &Pos,
    ) {
        context.save();

        context.set_fill_style_str("rgba(0, 0, 0, 0.55)");
        context.fill_rect(0.0, 0.0, 900.0, 600.0);

        LevelSelectScene::draw_rect(
            context,
            PANEL_LEFT,
            PANEL_TOP,
            PANEL_WIDTH,
            PANEL_HEIGHT,
            "#3b2b18",
            "#d9b36c",
        );

        context.set_text_align("center");

        context.set_font("bold 34px 黑体");
        context.set_fill_style_str("#ffe9b0");
        context
            .fill_text("选择关卡", PANEL_LEFT + PANEL_WIDTH / 2.0, PANEL_TOP + 52.0)
            .unwrap();

        context.set_font("16px 黑体");
        context.set_fill_style_str("#cbb38a");
        context
            .fill_text(
                "点击关卡开始战斗",
                PANEL_LEFT + PANEL_WIDTH / 2.0,
                PANEL_TOP + 80.0,
            )
            .unwrap();

        for (index, rect) in LevelSelectScene::button_rects(levels.len())
            .iter()
            .enumerate()
        {
            let hovered = LevelSelectScene::is_in_rect(mouse.left, mouse.top, rect);
            let fill = match hovered {
                true => "#7a5c33",
                false => "#5a4224",
            };
            let stroke = match hovered {
                true => "#ffe9b0",
                false => "#d9b36c",
            };

            LevelSelectScene::draw_rect(context, rect.0, rect.1, rect.2, rect.3, fill, stroke);

            if let Some(level) = levels.get(index) {
                let completed = results.get(index).copied().unwrap_or(false);
                let center_x = rect.0 + rect.2 / 2.0;

                context.set_font("28px 黑体");
                context.set_fill_style_str("#ffe9b0");
                context
                    .fill_text(&level.name, center_x, rect.1 + 34.0)
                    .unwrap();

                context.set_font("15px 黑体");
                context.set_fill_style_str(match completed {
                    true => "#8ff08f",
                    false => "#cbb38a",
                });
                let status = match completed {
                    true => String::from("已完成"),
                    false => format!("{} 面旗帜", level.flag_num),
                };
                context
                    .fill_text(&status, center_x, rect.1 + 60.0)
                    .unwrap();
            }
        }

        let back = LevelSelectScene::back_button_rect();
        let hovered = LevelSelectScene::is_in_rect(mouse.left, mouse.top, &back);

        LevelSelectScene::draw_rect(
            context,
            back.0,
            back.1,
            back.2,
            back.3,
            match hovered {
                true => "#7a5c33",
                false => "#4a3620",
            },
            "#d9b36c",
        );

        context.set_font("20px 黑体");
        context.set_fill_style_str("#ffe9b0");
        context
            .fill_text("返回菜单", back.0 + back.2 / 2.0, back.1 + 27.0)
            .unwrap();

        context.restore();
    }

    pub fn draw_result(context: &CanvasRenderingContext2d, win: bool) {
        context.save();

        context.set_fill_style_str("rgba(0, 0, 0, 0.45)");
        context.fill_rect(0.0, 0.0, 900.0, 600.0);

        match win {
            true => {
                let (left, top, width, height) = (240.0, 200.0, 420.0, 170.0);

                LevelSelectScene::draw_rect(context, left, top, width, height, "#3b2b18", "#d9b36c");

                context.set_text_align("center");
                context.set_font("bold 38px 黑体");
                context.set_fill_style_str("#ffe9b0");
                context
                    .fill_text("关卡完成！", left + width / 2.0, top + 72.0)
                    .unwrap();

                context.set_font("18px 黑体");
                context.set_fill_style_str("#cbb38a");
                context
                    .fill_text("点击任意位置返回选择关卡", left + width / 2.0, top + 120.0)
                    .unwrap();
            }
            false => {
                context.set_text_align("center");
                context.set_font("22px 黑体");
                context.set_fill_style_str("#ffe9b0");
                context
                    .fill_text("点击任意位置返回选择关卡", 450.0, 575.0)
                    .unwrap();
            }
        }

        context.restore();
    }
}
