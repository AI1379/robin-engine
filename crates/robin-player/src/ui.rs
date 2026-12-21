use anyhow::{Result, ensure};
use robin_core::{Action, Exit, Story};
use unicode_segmentation::UnicodeSegmentation;

use crate::{
    canvas::{Canvas, Color, Rect, WHITE, WIDTH},
    playback::{
        Input::{self, Story as Act, ToggleUi},
        Playback,
    },
};

const GOLD: Color = [255, 208, 139, 255];
const DIM: Color = [188, 203, 220, 255];
const INK: Color = [17, 28, 48, 255];
const BODY_SIZE: f32 = 26.;
const BODY_WIDTH: f32 = 1060.;
const MAX_CHOICES: usize = 4;
const NUMBERS: [&str; MAX_CHOICES] = ["01", "02", "03", "04"];
const CONTROLS: [(Input, &str, &str); 3] = [
    (Act(Action::Back), "←", "回退"),
    (Act(Action::Restart), "R", "重来"),
    (ToggleUi, "H", "隐藏"),
];

pub const UI_TEXT: &str = "01234←RH回退重来隐藏旁白显示全文继续请选择完◆";

fn lines<'a>(canvas: &Canvas, text: &'a str) -> Vec<&'a str> {
    let mut result = Vec::new();
    for line in text.split('\n') {
        let (mut start, mut width) = (0, 0.);
        for (i, part) in line.grapheme_indices(true) {
            let advance = canvas.measure(part, BODY_SIZE);
            if width + advance > BODY_WIDTH && i > start {
                result.push(&line[start..i]);
                start = i;
                width = 0.;
            }
            width += advance;
        }
        result.push(&line[start..]);
    }
    result
}

pub fn validate(canvas: &Canvas, story: &Story) -> Result<()> {
    let fits = |s: &str, size, width| !s.contains('\n') && canvas.measure(s, size) <= width;
    ensure!(fits(story.title(), 20., 500.), "标题过长或含有换行");
    for node in story.nodes() {
        let id = &node.id;
        ensure!(
            fits(node.speaker.as_deref().unwrap_or("旁白"), 28., 500.),
            "{id}：角色名过长或含有换行"
        );
        let body = lines(canvas, &node.text);
        ensure!(
            body.len() <= 2 && body.iter().all(|s| fits(s, BODY_SIZE, BODY_WIDTH)),
            "{id}：正文超出两行，请拆分节点"
        );
        if let Exit::Choices(choices) = &node.then {
            ensure!(
                choices.len() <= MAX_CHOICES,
                "{id}：单页最多显示 {MAX_CHOICES} 个选项"
            );
            for choice in choices {
                ensure!(fits(&choice.label, 22., 466.), "{id}：选项过长或含有换行");
            }
        }
    }
    Ok(())
}

fn choice_rect(i: usize, count: usize) -> Rect {
    [100., 310. - count as f32 * 37. + i as f32 * 74., 574., 60.]
}

fn control_rect(i: usize) -> Rect {
    [100. + i as f32 * 113., 655., 90., 40.]
}

pub fn hit_test(play: &Playback, position: [f32; 2]) -> Option<Input> {
    let [x, y] = position;
    let inside =
        |[left, top, w, h]: Rect| (left..left + w).contains(&x) && (top..top + h).contains(&y);
    if play.hidden {
        return None;
    }
    for (i, &(input, _, _)) in CONTROLS.iter().enumerate() {
        if inside(control_rect(i)) {
            return Some(input);
        }
    }
    if let Exit::Choices(choices) = &play.session.current().then
        && play.complete()
    {
        for i in 0..choices.len() {
            if inside(choice_rect(i, choices.len())) {
                return Some(Act(Action::Choose(i)));
            }
        }
    }
    None
}

pub fn paint(canvas: &mut Canvas, title: &str, play: &Playback, hover: Option<Input>) {
    canvas.begin();
    if play.hidden {
        return;
    }
    let node = play.session.current();
    let badge_width = canvas.measure(title, 20.) + 82.;
    canvas.fill([46., 38., badge_width, 46.], [13, 26, 47, 225]);
    // Film frame mark.
    canvas.fill([63., 51., 26., 20.], GOLD);
    canvas.fill([65., 55., 22., 12.], INK);
    for x in [66., 72., 78., 84.] {
        for y in [52., 68.] {
            canvas.fill([x, y, 2., 2.], INK);
        }
    }
    canvas.text(104., 68., 20., title, WHITE);

    canvas.gradient([0., 365., WIDTH, 175.], [8, 17, 36, 0], [8, 17, 36, 238]);
    canvas.gradient([0., 540., WIDTH, 180.], [8, 17, 36, 238], [8, 17, 36, 254]);
    let speaker = node.speaker.as_deref().unwrap_or("旁白");
    let end = 100. + canvas.measure(speaker, 28.);
    canvas.text(100., 527., 28., speaker, GOLD);
    canvas.text(end + 16., 522., 13., "◆", GOLD);
    canvas.fill([end + 40., 516., 1140. - end, 1.], [255, 220, 176, 95]);
    for (line, text) in lines(canvas, play.text()).iter().enumerate() {
        canvas.text(100., 583. + line as f32 * 41., BODY_SIZE, text, WHITE);
    }
    for (i, &(input, key, label)) in CONTROLS.iter().enumerate() {
        let [x, y, ..] = control_rect(i);
        let color = if input == Act(Action::Back) && !play.session.can_go_back() {
            [135, 150, 170, 180]
        } else if hover == Some(input) {
            GOLD
        } else {
            DIM
        };
        canvas.fill([x, y + 7., 28., 26.], [140, 173, 208, 50]);
        let left = x + 14. - canvas.measure(key, 15.) / 2.;
        canvas.text(left, y + 26., 15., key, color);
        canvas.text(x + 37., y + 26., 17., label, color);
    }

    let hint = if !play.complete() {
        "显示全文"
    } else {
        match &node.then {
            Exit::End => "完",
            Exit::Goto(_) => "继续",
            Exit::Choices(choices) => {
                for (i, choice) in choices.iter().enumerate() {
                    let rect = choice_rect(i, choices.len());
                    let [x, y, _, h] = rect;
                    let active = hover == Some(Act(Action::Choose(i)));
                    let (bg, fg, accent) = if active {
                        (GOLD, INK, INK)
                    } else {
                        ([13, 26, 47, 241], WHITE, GOLD)
                    };
                    canvas.fill(rect, bg);
                    canvas.fill([x, y, 4., h], GOLD);
                    canvas.text(x + 24., y + 37., 18., NUMBERS[i], accent);
                    canvas.fill([x + 65., y + 19., 1., 22.], accent);
                    canvas.text(x + 87., y + 38., 22., &choice.label, fg);
                }
                "请选择"
            }
        }
    };
    canvas.text(1148. - canvas.measure(hint, 18.), 681., 18., hint, WHITE);
    canvas.text(1165., 680., 15., "◆", GOLD);
}
