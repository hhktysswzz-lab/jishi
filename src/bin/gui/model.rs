use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub enabled: bool,
    pub minutes: u32,
    pub text: String,
    pub sound: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub items: [Item; 3],
    pub quiet: bool,
    pub start: u32,
    pub end: u32,
    pub seconds: u32,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            items: [
                (30, "喝几口水，补充水分。"),
                (45, "起身走一走，放松肩颈。"),
                (120, "安排几分钟运动，试试快走或伸展。"),
            ]
            .map(|(minutes, text)| Item {
                enabled: true,
                minutes,
                text: text.into(),
                sound: true,
            }),
            quiet: false,
            start: 1320,
            end: 480,
            seconds: 15,
        }
    }
}
impl Settings {
    pub fn validate(&self) -> Result<(), String> {
        if self.start >= 1440 || self.end >= 1440 || !(5..=60).contains(&self.seconds) {
            return Err("请检查时间设置".into());
        }
        if self.quiet && self.start == self.end {
            return Err("免打扰的起止时间不能相同".into());
        }
        for i in &self.items {
            if !(1..=1440).contains(&i.minutes)
                || i.text.trim().is_empty()
                || i.text.chars().count() > 48
                || i.text.chars().any(char::is_control)
            {
                return Err("间隔须为 1–1440 分钟，提醒文字须为 1–48 个字符".into());
            }
        }
        Ok(())
    }
    pub fn muted(&self, m: u32) -> bool {
        self.quiet
            && if self.start < self.end {
                (self.start..self.end).contains(&m)
            } else {
                m >= self.start || m < self.end
            }
    }
}
pub struct Schedule {
    pub settings: Settings,
    pub left: [u64; 3],
    pub paused: bool,
}
impl Schedule {
    pub fn new(settings: Settings) -> Self {
        let left = std::array::from_fn(|i| settings.items[i].minutes as u64 * 60);
        Self {
            settings,
            left,
            paused: false,
        }
    }
    pub fn apply(&mut self, new: Settings) {
        for (i, item) in new.items.iter().enumerate() {
            let old = &self.settings.items[i];
            if old.minutes != item.minutes || old.enabled != item.enabled {
                self.left[i] = item.minutes as u64 * 60
            }
        }
        self.settings = new;
    }
    pub fn tick(&mut self, elapsed: u64, minute: u32) -> Vec<Item> {
        let mut due = vec![];
        if self.paused {
            return due;
        }
        for (left, item) in self.left.iter_mut().zip(&self.settings.items) {
            if !item.enabled {
                continue;
            }
            if elapsed >= *left {
                let period = u64::from(item.minutes) * 60;
                *left = period - (elapsed - *left) % period;
                if !self.settings.muted(minute) {
                    due.push(item.clone())
                }
            } else {
                *left -= elapsed
            }
        }
        due
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quiet_hours() {
        let mut s = Settings {
            quiet: true,
            ..Default::default()
        };
        assert!(s.muted(1320) && s.muted(479) && !s.muted(480));
        s.start = 180;
        assert!(!s.muted(179) && s.muted(180) && !s.muted(480));
        s.end = 180;
        assert!(s.validate().is_err());
    }
    #[test]
    fn freeze_skip_resume() {
        let mut t = Schedule::new(Settings {
            quiet: true,
            ..Default::default()
        });
        t.paused = true;
        t.tick(300, 700);
        assert_eq!(t.left[0], 1800);
        t.paused = false;
        assert!(t.tick(1800, 0).is_empty());
        assert!(t.tick(1, 480).is_empty());
        assert_eq!(t.tick(10799, 700).len(), 3);
    }
    #[test]
    fn independent_edits() {
        let mut t = Schedule::new(Settings::default());
        t.tick(60, 0);
        let mut s = t.settings.clone();
        s.items[1].minutes = 1;
        s.items[0].sound = false;
        s.items[2].enabled = false;
        t.apply(s);
        assert_eq!(t.left[0], 1740);
        assert_eq!(t.tick(7200, 720).len(), 2);
    }
    #[test]
    fn settings_round_trip() {
        let mut s = Settings::default();
        let bytes = serde_json::to_vec(&s).unwrap();
        assert_eq!(s, serde_json::from_slice(&bytes).unwrap());
        s.items[1].text.clear();
        assert!(s.validate().is_err());
    }
}
