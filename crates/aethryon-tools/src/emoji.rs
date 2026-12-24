//! Emoji and symbol picker.
use aethryon_ui::theme::{CONTROL, SPACE};
use aethryon_ui::{Action, KeyStyle, Kind, Rect, TextBuffer, Ui};

const SEARCH: u64 = 1;
const CELL: u64 = 1000;

const SET: &str = "😀 grin,😃 smile,😄 happy,😁 beam,😆 laugh,😅 sweat,😂 joy,🤣 rofl,😊 blush,😇 angel,🙂 slight,🙃 upside,😉 wink,😌 relieved,😍 love eyes,🥰 hearts,😘 kiss,😋 yum,😜 tongue,🤪 zany,🤓 nerd,😎 cool,🤩 star,🥳 party,😏 smirk,😒 unamused,😞 sad,😔 pensive,😢 cry,😭 sob,😤 huff,😠 angry,😡 rage,🤯 mind blown,😳 flushed,🥵 hot,🥶 cold,😱 scream,😨 fear,🤔 think,🤫 quiet,🤭 oops,😴 sleep,🤒 sick,🤕 hurt,🤠 cowboy,👍 thumbs up yes,👎 thumbs down no,👌 ok,✌ peace,🤞 luck,🤝 handshake,👏 clap,🙌 raise,🙏 pray thanks,💪 strong,👋 wave,👀 eyes,🧠 brain,❤ heart red,🧡 heart orange,💛 heart yellow,💚 heart green,💙 heart blue,💜 heart purple,🖤 heart black,💔 broken,💯 hundred,✨ sparkle,⭐ star,🔥 fire,💥 boom,🎉 tada,🎂 cake,🎁 gift,🏆 trophy,⚽ football,🏏 cricket,🎮 game,🎵 note music,🎬 film,📷 camera,💻 laptop,🖥 desktop,⌨ keyboard,🖱 mouse,📱 phone,🔋 battery,🔌 plug,💡 idea,📁 folder,📄 page,📎 clip,📌 pin,📅 calendar,📈 chart up,📉 chart down,✅ check done,❌ cross,⚠ warning,❓ question,❗ exclaim,🔒 lock,🔑 key,🔍 search,⚙ gear,🛠 tools,🚀 rocket,✈ plane,🚗 car,🚲 bike,🏠 home,🏢 office,🌍 world,🌙 moon,☀ sun,☁ cloud,🌧 rain,⛈ storm,❄ snow,🌈 rainbow,🌸 flower,🌳 tree,🍎 apple,🍌 banana,🥭 mango,🍕 pizza,🍔 burger,🍚 rice,🍛 curry,🍵 tea,☕ coffee,🐱 cat,🐶 dog,🐟 fish,🐅 tiger,🐘 elephant,→ arrow right,← arrow left,↑ arrow up,↓ arrow down,• bullet,… ellipsis,— dash,× times,÷ divide,± plus minus,≈ approx,≠ not equal,≤ less equal,≥ greater equal,° degree,µ micro,© copyright,® registered,™ trademark,€ euro,£ pound,¥ yen,৳ taka,₹ rupee";

/// (symbol, search words) pairs matching the query.
pub fn matches(query: &str) -> Vec<(&'static str, &'static str)> {
    let q = query.trim().to_lowercase();
    SET.split(',')
        .filter_map(|e| e.split_once(' '))
        .filter(|(symbol, words)| q.is_empty() || words.contains(&q) || *symbol == q)
        .collect()
}

#[derive(Default)]
pub struct Picker {
    query: TextBuffer,
    top: usize,
    pub status: String,
}

impl Picker {
    pub fn scroll(&mut self, steps: i32) {
        let n = matches(self.query.text()).len();
        self.top = self
            .top
            .saturating_add_signed(steps.signum() as isize)
            .min(n / 8);
    }

    /// Returns the symbol to copy.
    pub fn handle(&mut self, action: Action) -> Option<&'static str> {
        match action {
            Action::Edited(SEARCH, t) => {
                self.query = t;
                self.top = 0;
                None
            }
            Action::Activated(id) => {
                let found = matches(self.query.text());
                let i = if id == SEARCH {
                    0
                } else {
                    id.checked_sub(CELL)? as usize
                };
                let symbol = found.get(i)?.0;
                self.status = format!("Copied {symbol}");
                Some(symbol)
            }
            _ => None,
        }
    }

    pub fn build(&self, ui: &mut Ui, width: f32, height: f32) {
        let full = width - 2.0 * SPACE;
        ui.add(
            SEARCH,
            Kind::Field(self.query.clone()),
            "Search emoji and symbols",
            Rect::new(SPACE, SPACE, full, CONTROL),
        );
        let cell = full / 8.0;
        let rows = ((height - 84.0) / cell).max(1.0) as usize;
        let found = matches(self.query.text());
        for (n, (i, (symbol, _))) in found
            .iter()
            .enumerate()
            .skip(self.top * 8)
            .take(rows * 8)
            .enumerate()
        {
            let r = Rect::new(
                SPACE + (n % 8) as f32 * cell,
                48.0 + (n / 8) as f32 * cell,
                cell - 4.0,
                cell - 4.0,
            );
            ui.add(CELL + i as u64, Kind::Key(KeyStyle::Digit), symbol, r);
        }
        ui.add(
            2,
            Kind::Label,
            &self.status,
            Rect::new(SPACE, height - 28.0, full, 22.0),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_finds_and_enter_copies_the_first() {
        assert!(matches("").len() > 150);
        let mut p = Picker::default();
        p.handle(Action::Edited(SEARCH, TextBuffer::new("taka")));
        assert_eq!(p.handle(Action::Activated(SEARCH)), Some("৳"));
    }
}
